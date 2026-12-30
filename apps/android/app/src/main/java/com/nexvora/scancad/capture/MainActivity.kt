package com.nexvora.scancad.capture

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import com.nexvora.scancad.capture.ui.navigation.CaptureAppShell
import com.nexvora.scancad.capture.ui.theme.NexvoraTheme

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        setContent {
            NexvoraTheme {
                CaptureAppShell()
            }
        }
    }
}
