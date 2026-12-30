package com.nexvora.scancad.capture

import android.content.Context
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.nexvora.scancad.capture.model.PairedDesktop
import com.nexvora.scancad.capture.network.PairingManager
import com.nexvora.scancad.capture.storage.OfflineProjectStore
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Test
import org.junit.runner.RunWith
import java.io.File

@RunWith(AndroidJUnit4::class)
class CaptureInstrumentedTest {
    @Test
    fun appContextAndScopedOfflineStoreWork() {
        val ctx = InstrumentationRegistry.getInstrumentation().targetContext
        assertEquals("com.nexvora.scancad.capture", ctx.packageName.removeSuffix(".debug"))
        val dir = File(ctx.filesDir, "instrumented_smoke_test")
        dir.deleteRecursively()
        try {
            val store = OfflineProjectStore(dir)
            val proj = store.createProject("Emulator Smoke", "Sleeve", "Synthetic")
            assertNotNull(store.getProject(proj.projectId))
        } finally {
            dir.deleteRecursively()
        }
    }

    @Test
    fun keystoreAesGcmPersistsRotatesAndWipesCredentials() {
        val ctx = InstrumentationRegistry.getInstrumentation().targetContext
        val secret = "ab".repeat(32)
        val pin1 = "cd".repeat(32)
        val pin2 = "ef".repeat(32)

        val pm1 = PairingManager.create(ctx)
        pm1.forgetPairing()
        val devId = pm1.deviceId
        pm1.savePaired(
            PairedDesktop(
                desktopId = "desk-inst",
                desktopName = "Lab PC",
                host = "192.168.1.10",
                port = 47812,
                deviceId = devId,
                sharedSecretHex = secret,
                tlsFingerprintSha256 = pin1,
                pairedAtUnix = System.currentTimeMillis() / 1000L,
            ),
        )

        // Confirm SharedPreferences does NOT store the shared secret in plaintext.
        val prefs = ctx.getSharedPreferences("scancad_capture_pairing_v1", Context.MODE_PRIVATE)
        val rawStored = prefs.getString("enc_paired_desktop", "").orEmpty()
        assertFalse(rawStored.contains(secret))

        // Reload fresh manager instance simulating app restart.
        val pm2 = PairingManager.create(ctx)
        assertEquals(devId, pm2.deviceId)
        assertEquals(secret, pm2.pairedDesktop?.sharedSecretHex)
        assertEquals(pin1, pm2.pairedDesktop?.tlsFingerprintSha256)

        // Certificate rotation persists encrypted.
        pm2.rotateTlsFingerprint(pin2)
        val pm3 = PairingManager.create(ctx)
        assertEquals(pin2, pm3.pairedDesktop?.tlsFingerprintSha256)

        // Synchronous wipe clears stored credential.
        pm3.forgetPairing()
        assertNull(PairingManager.create(ctx).pairedDesktop)
    }
}
