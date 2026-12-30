package com.nexvora.scancad.capture.network

import android.os.Build
import com.nexvora.scancad.capture.model.CaptureItem
import com.nexvora.scancad.capture.model.PairedDesktop
import com.nexvora.scancad.capture.model.PairingOffer
import com.nexvora.scancad.capture.model.ProtocolConstants
import com.nexvora.scancad.capture.storage.OfflineProjectStore
import org.json.JSONObject
import java.io.File
import java.net.InetAddress
import java.net.Socket
import java.net.URL
import java.net.URLEncoder
import java.nio.charset.StandardCharsets
import java.security.MessageDigest
import java.security.cert.CertificateException
import java.security.cert.X509Certificate
import javax.net.ssl.HostnameVerifier
import javax.net.ssl.HttpsURLConnection
import javax.net.ssl.SSLContext
import javax.net.ssl.SSLSocket
import javax.net.ssl.SSLSocketFactory
import javax.net.ssl.TrustManager
import javax.net.ssl.X509TrustManager

/** Structured HTTP failure carrying status code so WorkManager separates retryable vs permanent failures. */
class TransferHttpException(val statusCode: Int, override val message: String) :
    Exception(message)

/** Structured result of polling `GET /v1/pair/status` with one-time `X-ScanCAD-Pair-Code`. */
sealed class PairingPollResult {
    data object Pending : PairingPollResult()
    data class Approved(val desktop: PairedDesktop) : PairingPollResult()
    data class Denied(val reason: String) : PairingPollResult()
}

/**
 * Certificate-pinned HTTPS LAN client for **scanCAD Desktop** pairing and authenticated uploads.
 *
 * Android API 28 (Samsung Galaxy M20) through API 35 compatibility:
 * - Uses `SSLContext.getInstance("TLS")` instead of `getInstance("TLSv1.3")` because Android 9.0
 *   (API 28) throws `NoSuchAlgorithmException` for `"TLSv1.3"`.
 * - Wraps the socket factory to explicitly allow `TLSv1.3` (API 29+) and `TLSv1.2` (API 28+)
 *   only, disabling deprecated `SSLv3` / `TLSv1.0` / `TLSv1.1`.
 *
 * Security invariants:
 * - Never downgrades to cleartext HTTP (`usesCleartextTraffic="false"` preserved).
 * - Fails closed unless `tlsFingerprintSha256` is a valid 64-hex SHA-256 leaf DER pin.
 * - Verifies leaf certificate validity window and SHA-256 digest in constant time.
 * - Verifies local image SHA-256 before uploading to reject corrupted/truncated photographs.
 */
class TransferClient {
    fun verifyStatus(host: String, port: Int, pinHex: String): Result<JSONObject> = runCatching {
        val conn = openPinnedConnection(
            host = host,
            port = port,
            path = "/v1/status",
            pinHex = pinHex,
            method = "GET",
            readTimeoutMs = 8_000,
        )
        val (_, body) = readResponseWithCode(conn, "Status check failed")
        JSONObject(body)
    }

    fun requestPairing(
        offer: PairingOffer,
        deviceId: String,
        deviceName: String,
        nowUnix: Long = System.currentTimeMillis() / 1000L,
    ): Result<String> = runCatching {
        require(nowUnix <= offer.expiresAtUnix) {
            "Pairing code has expired; generate a fresh code on scanCAD Desktop"
        }
        val payload = JSONObject()
            .put("protocol_version", ProtocolConstants.PROTOCOL_VERSION)
            .put("device_id", deviceId)
            .put("device_name", deviceName)
            .put("model", "${Build.MANUFACTURER} ${Build.MODEL}")
            .put("pairing_code", offer.pairingCode)
            .put("requested_at_unix", nowUnix)
            .toString()
            .toByteArray(StandardCharsets.UTF_8)
        val conn = openPinnedConnection(
            host = offer.host,
            port = offer.port,
            path = "/v1/pair/request",
            pinHex = offer.tlsFingerprintSha256,
            method = "POST",
            readTimeoutMs = 10_000,
        )
        conn.doOutput = true
        conn.setRequestProperty("Content-Type", "application/json")
        conn.outputStream.use { it.write(payload) }
        readResponseWithCode(conn, "Pairing request rejected").second
    }

    fun pollPairing(
        offer: PairingOffer,
        deviceId: String,
    ): Result<String> = runCatching {
        val encodedId = URLEncoder.encode(deviceId, StandardCharsets.UTF_8.name())
        val conn = openPinnedConnection(
            host = offer.host,
            port = offer.port,
            path = "/v1/pair/status?device_id=$encodedId",
            pinHex = offer.tlsFingerprintSha256,
            method = "GET",
            readTimeoutMs = 10_000,
        )
        conn.setRequestProperty("X-ScanCAD-Pair-Code", offer.pairingCode)
        readResponseWithCode(conn, "Pairing status check failed").second
    }

    fun pollPairingStatus(
        offer: PairingOffer,
        deviceId: String,
        nowUnix: Long = System.currentTimeMillis() / 1000L,
    ): Result<PairingPollResult> = runCatching {
        if (nowUnix > offer.expiresAtUnix) {
            error("Pairing offer expired before desktop approval completed")
        }
        val encodedId = URLEncoder.encode(deviceId, StandardCharsets.UTF_8.name())
        val conn = openPinnedConnection(
            host = offer.host,
            port = offer.port,
            path = "/v1/pair/status?device_id=$encodedId",
            pinHex = offer.tlsFingerprintSha256,
            method = "GET",
            readTimeoutMs = 10_000,
        )
        conn.setRequestProperty("X-ScanCAD-Pair-Code", offer.pairingCode)
        val (code, body) = readResponseWithCode(conn, "Pairing status check failed")
        if (code == 202) {
            return@runCatching PairingPollResult.Pending
        }
        val obj = JSONObject(body)
        if (!obj.optBoolean("approved", false)) {
            return@runCatching PairingPollResult.Denied(
                obj.optString("reason", "Denied by desktop operator"),
            )
        }
        val secret = obj.getString("shared_secret_hex").trim().lowercase()
        require(secret.length == 64 && secret.all { it in "0123456789abcdef" }) {
            "Desktop returned invalid shared secret format"
        }
        val advertisedPin = obj.optString("tls_fingerprint_sha256", "").trim().lowercase()
        val finalPin = if (advertisedPin.length == 64) {
            require(
                MessageDigest.isEqual(
                    advertisedPin.toByteArray(StandardCharsets.UTF_8),
                    offer.tlsFingerprintSha256.trim().lowercase().toByteArray(StandardCharsets.UTF_8),
                )
            ) {
                "Desktop TLS fingerprint changed during pairing; aborting"
            }
            advertisedPin
        } else {
            offer.tlsFingerprintSha256.trim().lowercase()
        }
        PairingPollResult.Approved(
            PairedDesktop(
                desktopId = obj.optString("desktop_id", offer.desktopId),
                desktopName = obj.optString("desktop_name", offer.desktopName),
                host = offer.host,
                port = offer.port,
                deviceId = deviceId,
                sharedSecretHex = secret,
                tlsFingerprintSha256 = finalPin,
                pairedAtUnix = nowUnix,
            ),
        )
    }

    fun uploadImage(
        desktop: PairedDesktop,
        projectId: String,
        item: CaptureItem,
        imageFile: File,
    ): Result<String> = runCatching {
        require(imageFile.exists() && imageFile.isFile) { "Capture file missing: ${imageFile.name}" }
        val fileLen = imageFile.length()
        require(fileLen in 1L..ProtocolConstants.MAX_IMAGE_BYTES) {
            "Image is empty or exceeds 64 MiB safety cap"
        }
        val bytes = imageFile.readBytes()
        val actualSha = OfflineProjectStore.sha256Hex(bytes)
        require(actualSha.equals(item.sha256.trim(), ignoreCase = true)) {
            "Local capture SHA-256 mismatch — file may be corrupted or truncated"
        }
        val path = "/v1/transfer/image"
        val auth = RequestSigner.signHeaders(
            deviceId = desktop.deviceId,
            sharedSecretHex = desktop.sharedSecretHex,
            method = "POST",
            path = path,
            body = bytes,
        )
        val meta = JSONObject()
            .put("project_id", projectId)
            .put("piece_name", item.pieceName)
            .put("piece_kind", item.pieceKind.wireName)
            .put("filename", imageFile.name)
            .put(
                "mime_type",
                when {
                    imageFile.name.endsWith(".pgm", true) -> "image/x-portable-graymap"
                    imageFile.name.endsWith(".png", true) -> "image/png"
                    else -> "image/jpeg"
                },
            )
            .put("sha256", actualSha)
            .put("calibration_status", item.calibrationBadge.wireName)
            .put("capture_timestamp_unix", item.capturedAtUnix)
            .put("exif_orientation", item.exifOrientation)
            .put("notes", item.notes)
            .toString()
        val encodedMeta = URLEncoder.encode(meta, StandardCharsets.UTF_8.name())

        val conn = openPinnedConnection(
            host = desktop.host,
            port = desktop.port,
            path = path,
            pinHex = desktop.tlsFingerprintSha256,
            method = "POST",
            readTimeoutMs = 30_000,
        )
        conn.doOutput = true
        conn.setFixedLengthStreamingMode(bytes.size)
        auth.forEach { (k, v) -> conn.setRequestProperty(k, v) }
        conn.setRequestProperty("X-ScanCAD-Meta", encodedMeta)
        conn.outputStream.use { it.write(bytes) }
        readResponseWithCode(conn, "Image upload failed").second
    }

    fun uploadPackage(
        desktop: PairedDesktop,
        packageFile: File,
    ): Result<String> = runCatching {
        require(packageFile.exists() && packageFile.isFile) { "Package file missing" }
        val fileLen = packageFile.length()
        require(fileLen in 1L..(256L * 1024L * 1024L)) {
            "Package is empty or exceeds 256 MiB safety cap"
        }
        val bytes = packageFile.readBytes()
        val path = "/v1/transfer/package"
        val auth = RequestSigner.signHeaders(
            deviceId = desktop.deviceId,
            sharedSecretHex = desktop.sharedSecretHex,
            method = "POST",
            path = path,
            body = bytes,
        )
        val conn = openPinnedConnection(
            host = desktop.host,
            port = desktop.port,
            path = path,
            pinHex = desktop.tlsFingerprintSha256,
            method = "POST",
            readTimeoutMs = 60_000,
        )
        conn.doOutput = true
        conn.setFixedLengthStreamingMode(bytes.size)
        auth.forEach { (k, v) -> conn.setRequestProperty(k, v) }
        conn.outputStream.use { it.write(bytes) }
        readResponseWithCode(conn, "Package upload failed").second
    }

    private fun readResponseWithCode(conn: HttpsURLConnection, errPrefix: String): Pair<Int, String> {
        return try {
            val code = conn.responseCode
            val body = (if (code in 200..299) conn.inputStream else conn.errorStream)
                ?.bufferedReader()?.use { it.readText() }.orEmpty()
            if (code !in 200..299) {
                throw TransferHttpException(code, "$errPrefix ($code): $body")
            }
            code to body
        } finally {
            conn.disconnect()
        }
    }

    private fun openPinnedConnection(
        host: String,
        port: Int,
        path: String,
        pinHex: String,
        method: String,
        readTimeoutMs: Int,
    ): HttpsURLConnection {
        require(host.isNotBlank() && !host.contains("/") && !host.contains("@")) {
            "Invalid desktop host"
        }
        require(port in 1..65535) { "Invalid desktop port: $port" }
        val normalizedPin = pinHex.trim().lowercase()
        require(normalizedPin.length == 64 && normalizedPin.all { it in "0123456789abcdef" }) {
            "Missing or invalid TLS certificate SHA-256 pin; refusing unpinned HTTPS connection"
        }
        val sslContext = buildPinnedSslContext(normalizedPin)
        val url = URL("https://$host:$port$path")
        return (url.openConnection() as HttpsURLConnection).apply {
            requestMethod = method
            connectTimeout = 8_000
            readTimeout = readTimeoutMs
            useCaches = false
            sslSocketFactory = TlsVersionEnforcingSocketFactory(sslContext.socketFactory)
            // Certificate identity is strictly enforced by exact SHA-256 DER leaf pin above.
            hostnameVerifier = HostnameVerifier { sessionHost, _ ->
                sessionHost.equals(host, ignoreCase = true)
            }
        }
    }

    /**
     * Restricts negotiated TLS protocol versions strictly to TLS 1.3 (API 29+) and TLS 1.2
     * (required for Android API 28 / Samsung Galaxy M20). Legacy SSLv3/TLS 1.0/1.1 are rejected.
     */
    internal class TlsVersionEnforcingSocketFactory(
        private val delegate: SSLSocketFactory,
    ) : SSLSocketFactory() {
        override fun getDefaultCipherSuites(): Array<String> = delegate.defaultCipherSuites
        override fun getSupportedCipherSuites(): Array<String> = delegate.supportedCipherSuites

        override fun createSocket(s: Socket, host: String, port: Int, autoClose: Boolean): Socket =
            restrict(delegate.createSocket(s, host, port, autoClose))

        override fun createSocket(host: String, port: Int): Socket =
            restrict(delegate.createSocket(host, port))

        override fun createSocket(host: String, port: Int, localHost: InetAddress, localPort: Int): Socket =
            restrict(delegate.createSocket(host, port, localHost, localPort))

        override fun createSocket(host: InetAddress, port: Int): Socket =
            restrict(delegate.createSocket(host, port))

        override fun createSocket(
            address: InetAddress,
            port: Int,
            localAddress: InetAddress,
            localPort: Int,
        ): Socket = restrict(delegate.createSocket(address, port, localAddress, localPort))

        private fun restrict(socket: Socket): Socket {
            if (socket is SSLSocket) {
                val allowed = selectSafeTlsProtocols(socket.supportedProtocols)
                require(allowed.isNotEmpty()) {
                    "Device does not support TLSv1.2 or TLSv1.3; refusing insecure transport"
                }
                socket.enabledProtocols = allowed
            }
            return socket
        }
    }

    companion object {
        private val PREFERRED_PROTOCOLS = arrayOf("TLSv1.3", "TLSv1.2")

        /** Exposed for JVM unit tests verifying API 28 (TLSv1.2-only) & API 29+ (TLSv1.3+1.2) negotiation. */
        internal fun selectSafeTlsProtocols(supported: Array<String>): Array<String> =
            PREFERRED_PROTOCOLS.filter { supported.contains(it) }.toTypedArray()

        internal fun buildPinnedTrustManager(expectedSha256Hex: String): X509TrustManager {
            val normalized = expectedSha256Hex.trim().lowercase()
            require(normalized.length == 64 && normalized.all { it in "0123456789abcdef" }) {
                "Invalid SHA-256 certificate pin"
            }
            val expectedBytes = normalized.chunked(2).map { it.toInt(16).toByte() }.toByteArray()
            return object : X509TrustManager {
                override fun checkClientTrusted(chain: Array<out X509Certificate>?, authType: String?) {
                    throw CertificateException("Client trust not supported")
                }

                override fun checkServerTrusted(chain: Array<out X509Certificate>?, authType: String?) {
                    val leaf = chain?.firstOrNull()
                        ?: throw CertificateException("Server presented empty certificate chain")
                    leaf.checkValidity()
                    val actual = MessageDigest.getInstance("SHA-256").digest(leaf.encoded)
                    if (!MessageDigest.isEqual(actual, expectedBytes)) {
                        throw CertificateException("Desktop TLS certificate SHA-256 pin mismatch")
                    }
                }

                override fun getAcceptedIssuers(): Array<X509Certificate> = emptyArray()
            }
        }

        internal fun buildPinnedSslContext(expectedSha256Hex: String): SSLContext {
            val trustManager = buildPinnedTrustManager(expectedSha256Hex)
            // Use "TLS" (NOT "TLSv1.3") so Android API 28 (Samsung Galaxy M20) initializes cleanly.
            // TlsVersionEnforcingSocketFactory then restricts sockets strictly to TLSv1.3 / TLSv1.2.
            return SSLContext.getInstance("TLS").apply {
                init(null, arrayOf<TrustManager>(trustManager), null)
            }
        }
    }
}
