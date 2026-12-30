package com.nexvora.scancad.capture.rust

import com.nexvora.scancad.capture.model.CalibrationBadge
import com.nexvora.scancad.capture.model.CaptureGuidance
import com.nexvora.scancad.capture.model.GuidanceIssue
import com.nexvora.scancad.capture.model.PairingOffer
import com.nexvora.scancad.capture.model.ProtocolConstants
import org.json.JSONObject
import java.net.URLDecoder
import java.nio.charset.StandardCharsets

/**
 * Thin Kotlin wrapper over `libscancad_android_jni.so` (backed by pure-Rust
 * `scancad-camera-quality`, `scancad-transfer-protocol`, and `scancad-mobile-core`).
 *
 * When running JVM unit tests where native `.so` files are absent, deterministic Kotlin
 * URI validation remains functional and frame analysis reports `nativeLoaded = false`.
 */
object ScanCadNative {
    val nativeLoaded: Boolean = try {
        System.loadLibrary("scancad_android_bridge")
        System.loadLibrary("scancad_android_jni")
        true
    } catch (_: UnsatisfiedLinkError) {
        false
    }

    private external fun nativeAnalyzeFrame(
        gray: ByteArray,
        width: Int,
        height: Int,
        prevGray: ByteArray?,
    ): String

    private external fun nativeParsePairingUri(uri: String): String

    fun analyzeFrame(
        gray: ByteArray,
        width: Int,
        height: Int,
        prevGray: ByteArray? = null,
    ): CaptureGuidance {
        val expectedPixels = width.toLong() * height.toLong()
        val maxPixels = 48L * 1024L * 1024L
        if (!nativeLoaded || width < 8 || height < 8 || expectedPixels <= 0L || expectedPixels > maxPixels || gray.size.toLong() < expectedPixels) {
            return CaptureGuidance(
                width = width,
                height = height,
                calibrationStatus = CalibrationBadge.UNCALIBRATED,
                readyToCapture = false,
                issues = listOf(
                    GuidanceIssue(
                        code = if (!nativeLoaded) "NATIVE_UNAVAILABLE" else "INVALID_FRAME",
                        severity = "WARN",
                        headline = if (!nativeLoaded) "Native analyzer offline" else "Frame unavailable",
                        instruction = "Ensure APK was built with Rust JNI libraries or capture manually.",
                        metric = "${width}x$height",
                    )
                ),
            )
        }
        val raw = nativeAnalyzeFrame(gray, width, height, prevGray)
        return parseGuidanceJson(raw)
    }

    fun parsePairingUri(uri: String): Result<PairingOffer> {
        val raw = if (nativeLoaded) {
            nativeParsePairingUri(uri)
        } else {
            return parsePairingUriFallback(uri)
        }
        return runCatching {
            val obj = JSONObject(raw)
            if (obj.has("error")) {
                throw IllegalArgumentException(obj.getString("error"))
            }
            PairingOffer(
                protocolVersion = obj.optString("protocol_version", ProtocolConstants.PROTOCOL_VERSION),
                desktopId = obj.getString("desktop_id"),
                desktopName = obj.optString("desktop_name", "scanCAD Desktop"),
                host = obj.getString("host"),
                port = obj.getInt("port"),
                pairingCode = obj.getString("pairing_code"),
                tlsFingerprintSha256 = obj.optString("tls_fingerprint_sha256", ""),
                expiresAtUnix = obj.getLong("expires_at_unix"),
            )
        }
    }

    internal fun parseGuidanceJson(raw: String): CaptureGuidance {
        val obj = JSONObject(raw)
        if (obj.has("error")) {
            return CaptureGuidance(
                calibrationStatus = CalibrationBadge.UNCALIBRATED,
                issues = listOf(
                    GuidanceIssue(
                        code = "BRIDGE_ERROR",
                        severity = "ERROR",
                        headline = "Analysis failed",
                        instruction = obj.getString("error"),
                        metric = "",
                    )
                ),
            )
        }
        val badge = when (obj.optString("calibration_status")) {
            "MARKERS_DETECTED" -> CalibrationBadge.MARKERS_DETECTED
            "UNCALIBRATED_INCOMPLETE_MARKERS" -> CalibrationBadge.INCOMPLETE_MARKERS
            else -> CalibrationBadge.UNCALIBRATED
        }
        val issuesArr = obj.optJSONArray("issues")
        val issues = buildList {
            if (issuesArr != null) {
                for (i in 0 until issuesArr.length()) {
                    val io = issuesArr.getJSONObject(i)
                    add(
                        GuidanceIssue(
                            code = io.optString("code"),
                            severity = io.optString("severity", "WARN"),
                            headline = io.optString("headline"),
                            instruction = io.optString("instruction"),
                            metric = io.optString("metric"),
                        )
                    )
                }
            }
        }
        return CaptureGuidance(
            width = obj.optInt("width"),
            height = obj.optInt("height"),
            sharpnessLaplacian = obj.optDouble("sharpness_laplacian", 0.0),
            meanLuma = obj.optDouble("mean_luma", 0.0),
            unevenSpread = obj.optDouble("uneven_illumination_spread", 0.0),
            detectedArucoMarkers = obj.optInt("detected_aruco_markers", 0),
            detectedCharucoCorners = obj.optInt("detected_charuco_corners", 0),
            calibrationStatus = badge,
            borderClipped = obj.optBoolean("border_clipped", false),
            readyToCapture = obj.optBoolean("ready_to_capture", false),
            recommendRetake = obj.optBoolean("recommend_retake", false),
            issues = issues,
        )
    }

    internal fun parsePairingUriFallback(uri: String): Result<PairingOffer> = runCatching {
        val trimmed = uri.trim()
        require(trimmed.startsWith("scancad-pair://v1?")) {
            "Unsupported pairing URI scheme"
        }
        val query = trimmed.removePrefix("scancad-pair://v1?")
        val params = mutableMapOf<String, String>()
        for (pair in query.split('&')) {
            if (pair.isEmpty()) continue
            val idx = pair.indexOf('=')
            require(idx > 0) { "Malformed pairing URI parameter" }
            val k = URLDecoder.decode(pair.substring(0, idx), StandardCharsets.UTF_8.name())
            val v = URLDecoder.decode(pair.substring(idx + 1), StandardCharsets.UTF_8.name())
            params[k] = v
        }
        val version = params["v"] ?: ProtocolConstants.PROTOCOL_VERSION
        require(version == ProtocolConstants.PROTOCOL_VERSION) {
            "Incompatible protocol version '$version'"
        }
        val host = params["host"]?.takeIf { it.isNotBlank() } ?: error("Missing host")
        val port = params["port"]?.toIntOrNull()?.takeIf { it in 1..65535 } ?: error("Invalid port")
        val code = params["code"]?.takeIf { it.length == 6 && it.all(Char::isDigit) }
            ?: error("Pairing code must be 6 digits")
        val id = params["id"]?.takeIf { it.isNotBlank() } ?: error("Missing desktop_id")
        val exp = params["exp"]?.toLongOrNull() ?: error("Missing expiry")
        PairingOffer(
            protocolVersion = version,
            desktopId = id,
            desktopName = params["name"] ?: "scanCAD Desktop",
            host = host,
            port = port,
            pairingCode = code,
            tlsFingerprintSha256 = params["fp"] ?: "",
            expiresAtUnix = exp,
        )
    }
}
