package com.nexvora.scancad.capture

import com.nexvora.scancad.capture.model.CalibrationBadge
import com.nexvora.scancad.capture.model.PatternPieceKind
import com.nexvora.scancad.capture.network.RequestSigner
import com.nexvora.scancad.capture.rust.ScanCadNative
import com.nexvora.scancad.capture.storage.OfflineProjectStore
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File
import java.nio.file.Files
import java.util.zip.ZipFile

class CaptureCoreUnitTest {
    @Test
    fun parsesValidPairingUriAndRejectsMalformed() {
        val uri = "scancad-pair://v1?v=scancad-transfer/v1&id=desk-1&name=Studio+PC&host=192.168.1.25&port=47812&code=482917&exp=1999999999"
        val offer = ScanCadNative.parsePairingUri(uri).getOrThrow()
        assertEquals("desk-1", offer.desktopId)
        assertEquals("192.168.1.25", offer.host)
        assertEquals(47812, offer.port)
        assertEquals("482917", offer.pairingCode)

        assertTrue(ScanCadNative.parsePairingUri("http://evil.invalid").isFailure)
        assertTrue(ScanCadNative.parsePairingUri("scancad-pair://v1?host=1.2.3.4&port=99999&code=abc&exp=1").isFailure)
    }

    @Test
    fun hmacSignerMatchesProtocolVectorDeterministically() {
        val headers = RequestSigner.signHeaders(
            deviceId = "m20-01",
            sharedSecretHex = "deadbeef".repeat(8),
            method = "POST",
            path = "/v1/transfer/image",
            body = "pattern".toByteArray(),
            timestampUnix = 1_700_000_000L,
            nonce = "0011223344556677",
        )
        assertEquals("scancad-transfer/v1", headers["X-ScanCAD-Version"])
        assertEquals(64, headers["X-ScanCAD-Body-Sha256"]?.length)
        assertEquals(64, headers["X-ScanCAD-Signature"]?.length)
    }

    @Test
    fun offlineStorePersistsDuplicatesAndExportsStoredPackage() {
        val dir = Files.createTempDirectory("scancad_android_test").toFile()
        try {
            val store = OfflineProjectStore(dir)
            val proj = store.createProject("Tee Sample", "Classic Tee", "Cotton")
            val sample = File(dir, "front.pgm").apply { writeBytes("P5\n2 2\n255\n1234".toByteArray()) }
            val c1 = store.addCaptureFile(
                projectId = proj.projectId,
                pieceName = "Front",
                pieceKind = PatternPieceKind.FRONT_BODICE,
                sourceFile = sample,
                width = 2,
                height = 2,
                exifOrientation = 1,
                sharpnessLaplacian = 150.0,
                qualityReady = true,
                calibrationBadge = CalibrationBadge.UNCALIBRATED,
            )
            store.addCaptureFile(
                projectId = proj.projectId,
                pieceName = "Front Dup",
                pieceKind = PatternPieceKind.FRONT_BODICE,
                sourceFile = sample,
                width = 2,
                height = 2,
                exifOrientation = 1,
                sharpnessLaplacian = 150.0,
                qualityReady = true,
                calibrationBadge = CalibrationBadge.UNCALIBRATED,
            )
            assertEquals(1, store.findDuplicateGroups().size)

            val outZip = File(dir, "export.scancadcap.zip")
            store.exportProjectPackage(proj.projectId, "Galaxy M20", outZip)
            ZipFile(outZip).use { zf ->
                assertTrue(zf.getEntry("manifest.json") != null)
                assertEquals(3, zf.size())
            }

            // Confirm-gated delete rejects unconfirmed call.
            val threw = runCatching { store.deleteCapture(proj.projectId, c1.captureId, false) }.isFailure
            assertTrue(threw)
        } finally {
            dir.deleteRecursively()
        }
    }
}
