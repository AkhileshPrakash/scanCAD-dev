package com.nexvora.scancad.capture

import com.nexvora.scancad.capture.model.CalibrationBadge
import com.nexvora.scancad.capture.model.PairedDesktop
import com.nexvora.scancad.capture.model.PairingOffer
import com.nexvora.scancad.capture.model.PatternPieceKind
import com.nexvora.scancad.capture.model.ProtocolConstants
import com.nexvora.scancad.capture.network.InMemoryCredentialStore
import com.nexvora.scancad.capture.network.PairingManager
import com.nexvora.scancad.capture.network.TransferClient
import com.nexvora.scancad.capture.network.TransferFailureKind
import com.nexvora.scancad.capture.network.TransferHttpException
import com.nexvora.scancad.capture.network.TransferWorker
import com.nexvora.scancad.capture.storage.OfflineProjectStore
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File
import java.io.IOException
import java.nio.file.Files
import java.security.cert.CertificateException
import javax.net.ssl.SSLHandshakeException

class ConnectivityAndSecurityTest {
    private val validSecret = "ab".repeat(32)
    private val validPin = "cd".repeat(32)
    private val rotatedPin = "ef".repeat(32)

    private fun sampleDesktop(deviceId: String) = PairedDesktop(
        desktopId = "studio-pc-01",
        desktopName = "Studio PC",
        host = "192.168.1.50",
        port = 47812,
        deviceId = deviceId,
        sharedSecretHex = validSecret,
        tlsFingerprintSha256 = validPin,
        pairedAtUnix = 1_700_000_000L,
    )

    @Test
    fun credentialPersistenceAndDeviceIdSurviveSimulatedRestart() {
        val backing = mutableMapOf<String, String>()
        val firstRun = PairingManager(InMemoryCredentialStore(backing))
        val devId = firstRun.deviceId
        firstRun.savePaired(sampleDesktop(devId))

        // Simulate app termination & cold restart over the same persisted map.
        val afterRestart = PairingManager(InMemoryCredentialStore(backing))
        assertEquals(devId, afterRestart.deviceId)
        val restored = afterRestart.pairedDesktop
        assertNotNull(restored)
        assertEquals(validSecret, restored?.sharedSecretHex)
        assertEquals(validPin, restored?.tlsFingerprintSha256)
    }

    @Test
    fun credentialRevocationClearsCredentialsSynchronously() {
        val backing = mutableMapOf<String, String>()
        val pm = PairingManager(InMemoryCredentialStore(backing))
        pm.savePaired(sampleDesktop(pm.deviceId))
        pm.forgetPairing()
        assertNull(pm.pairedDesktop)

        val restarted = PairingManager(InMemoryCredentialStore(backing))
        assertNull(restarted.pairedDesktop)
    }

    @Test
    fun certificateRotationPersistsNewPinAndRejectsInvalidPin() {
        val backing = mutableMapOf<String, String>()
        val pm = PairingManager(InMemoryCredentialStore(backing))
        pm.savePaired(sampleDesktop(pm.deviceId))

        val bad = runCatching { pm.rotateTlsFingerprint("not-a-valid-pin") }
        assertTrue(bad.isFailure)

        pm.rotateTlsFingerprint(rotatedPin.uppercase())
        val reloaded = PairingManager(InMemoryCredentialStore(backing))
        assertEquals(rotatedPin, reloaded.pairedDesktop?.tlsFingerprintSha256)
    }

    @Test
    fun pendingOfferSurvivesRestartWhenUnexpiredAndClearsWhenExpired() {
        val backing = mutableMapOf<String, String>()
        val pm = PairingManager(InMemoryCredentialStore(backing))
        val offer = PairingOffer(
            protocolVersion = ProtocolConstants.PROTOCOL_VERSION,
            desktopId = "desk-1",
            desktopName = "Studio",
            host = "192.168.1.50",
            port = 47812,
            pairingCode = "482917",
            tlsFingerprintSha256 = validPin,
            expiresAtUnix = 2_000_000_000L,
        )
        pm.savePendingOffer(offer)

        val restarted = PairingManager(InMemoryCredentialStore(backing))
        assertNotNull(restarted.loadActivePendingOffer(nowUnix = 1_999_999_990L))
        assertNull(restarted.loadActivePendingOffer(nowUnix = 2_000_000_001L))
        assertNull(restarted.loadActivePendingOffer(nowUnix = 1_999_999_990L))
    }

    @Test
    fun expiredOfferRejectedBeforeNetworkConnection() {
        val expired = PairingOffer(
            protocolVersion = ProtocolConstants.PROTOCOL_VERSION,
            desktopId = "desk-1",
            desktopName = "Studio",
            host = "127.0.0.1",
            port = 47812,
            pairingCode = "123456",
            tlsFingerprintSha256 = validPin,
            expiresAtUnix = 1_000L,
        )
        val res = TransferClient().requestPairing(
            offer = expired,
            deviceId = "m20",
            deviceName = "Galaxy M20",
            nowUnix = 1_500L,
        )
        assertTrue(res.isFailure)
        assertTrue(res.exceptionOrNull()?.message?.contains("expired", ignoreCase = true) == true)
    }

    @Test
    fun api28TlsProtocolSelectionSupportsTls12AndRejectsLegacyOnly() {
        // Android 9.0 (API 28 — Samsung Galaxy M20): TLSv1.2 only, no TLSv1.3 in Conscrypt default.
        assertArrayEquals(
            arrayOf("TLSv1.2"),
            TransferClient.selectSafeTlsProtocols(arrayOf("SSLv3", "TLSv1", "TLSv1.1", "TLSv1.2")),
        )
        // Android 10+ (API 29–35): negotiates TLSv1.3 with TLSv1.2 fallback.
        assertArrayEquals(
            arrayOf("TLSv1.3", "TLSv1.2"),
            TransferClient.selectSafeTlsProtocols(arrayOf("TLSv1", "TLSv1.1", "TLSv1.2", "TLSv1.3")),
        )
        // Legacy-only server/device must yield empty set (fail closed).
        assertArrayEquals(
            emptyArray<String>(),
            TransferClient.selectSafeTlsProtocols(arrayOf("SSLv3", "TLSv1", "TLSv1.1")),
        )
    }

    @Test
    fun trustManagerFailsClosedOnEmptyChainOrInvalidPin() {
        assertTrue(runCatching { TransferClient.buildPinnedTrustManager("short") }.isFailure)
        val tm = TransferClient.buildPinnedTrustManager(validPin)
        assertTrue(runCatching { tm.checkServerTrusted(null, "RSA") }.isFailure)
        assertTrue(runCatching { tm.checkServerTrusted(emptyArray(), "RSA") }.isFailure)
    }

    @Test
    fun corruptedPhotographRejectedBeforeUpload() {
        val dir = Files.createTempDirectory("scancad_corrupt_test").toFile()
        try {
            val store = OfflineProjectStore(dir)
            val proj = store.createProject("Shirt", "Draft", "")
            val src = File(dir, "front.pgm").apply { writeBytes("ORIGINAL_BYTES".toByteArray()) }
            val item = store.addCaptureFile(
                projectId = proj.projectId,
                pieceName = "Front",
                pieceKind = PatternPieceKind.FRONT_BODICE,
                sourceFile = src,
                width = 4,
                height = 4,
                exifOrientation = 1,
                sharpnessLaplacian = 100.0,
                qualityReady = true,
                calibrationBadge = CalibrationBadge.UNCALIBRATED,
            )
            val storedFile = store.resolveSafe(item.relativeImagePath)
            storedFile.writeBytes("CORRUPTED_BYTES".toByteArray())

            val res = TransferClient().uploadImage(sampleDesktop("m20"), proj.projectId, item, storedFile)
            assertTrue(res.isFailure)
            assertTrue(res.exceptionOrNull()?.message?.contains("SHA-256", ignoreCase = true) == true)
        } finally {
            dir.deleteRecursively()
        }
    }

    @Test
    fun transferWorkerClassifiesPermanentVsRetryableFailures() {
        assertEquals(TransferFailureKind.PERMANENT, TransferWorker.classifyFailure(TransferHttpException(401, "revoked")))
        assertEquals(TransferFailureKind.PERMANENT, TransferWorker.classifyFailure(TransferHttpException(403, "forbidden")))
        assertEquals(TransferFailureKind.PERMANENT, TransferWorker.classifyFailure(TransferHttpException(422, "corrupt")))
        assertEquals(TransferFailureKind.PERMANENT, TransferWorker.classifyFailure(CertificateException("pin mismatch")))
        assertEquals(TransferFailureKind.PERMANENT, TransferWorker.classifyFailure(SSLHandshakeException("handshake failed")))
        assertEquals(TransferFailureKind.RETRYABLE, TransferWorker.classifyFailure(IOException("wifi dropped")))
        assertEquals(TransferFailureKind.RETRYABLE, TransferWorker.classifyFailure(TransferHttpException(429, "rate limit")))
        assertEquals(TransferFailureKind.RETRYABLE, TransferWorker.classifyFailure(TransferHttpException(503, "restarting")))
    }

    @Test
    fun offlineStoreMarksTransferredAndReloadsAcrossRestart() {
        val dir = Files.createTempDirectory("scancad_mark_tx").toFile()
        try {
            val store = OfflineProjectStore(dir)
            val proj = store.createProject("Sleeve", "Draft", "")
            val src = File(dir, "sleeve.pgm").apply { writeBytes("P5\n2 2\n255\n1234".toByteArray()) }
            val item = store.addCaptureFile(
                projectId = proj.projectId,
                pieceName = "Sleeve",
                pieceKind = PatternPieceKind.SLEEVE,
                sourceFile = src,
                width = 2,
                height = 2,
                exifOrientation = 1,
                sharpnessLaplacian = 90.0,
                qualityReady = true,
                calibrationBadge = CalibrationBadge.UNCALIBRATED,
            )
            assertNull(item.transferredAtUnix)
            store.markTransferred(proj.projectId, item.captureId, 1_750_000_000L)

            val reloaded = OfflineProjectStore(dir)
            val reloadedItem = reloaded.getProject(proj.projectId)?.captures?.first()
            assertEquals(1_750_000_000L, reloadedItem?.transferredAtUnix)
        } finally {
            dir.deleteRecursively()
        }
    }

    @Test
    fun pairingManagerRejectsWeakSecretOrMissingPin() {
        val pm = PairingManager(InMemoryCredentialStore())
        val badSecret = sampleDesktop(pm.deviceId).copy(sharedSecretHex = "1234")
        assertTrue(runCatching { pm.savePaired(badSecret) }.isFailure)
        val badPin = sampleDesktop(pm.deviceId).copy(tlsFingerprintSha256 = "")
        assertTrue(runCatching { pm.savePaired(badPin) }.isFailure)
    }
}
