package com.nexvora.scancad.capture.ui.screens

import android.Manifest
import android.content.pm.PackageManager
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.camera.view.PreviewView
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.CameraAlt
import androidx.compose.material.icons.filled.FlashOff
import androidx.compose.material.icons.filled.FlashOn
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Slider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.core.content.ContextCompat
import androidx.lifecycle.compose.LocalLifecycleOwner
import com.nexvora.scancad.capture.camera.CameraXController
import com.nexvora.scancad.capture.model.CalibrationBadge
import com.nexvora.scancad.capture.model.CaptureGuidance
import com.nexvora.scancad.capture.model.CaptureSettings
import com.nexvora.scancad.capture.model.PatternPieceKind
import com.nexvora.scancad.capture.ui.theme.NexvoraBlueGrey
import com.nexvora.scancad.capture.ui.theme.NexvoraErrorCoral
import com.nexvora.scancad.capture.ui.theme.NexvoraGlassSurface
import com.nexvora.scancad.capture.ui.theme.NexvoraLime
import com.nexvora.scancad.capture.ui.theme.NexvoraMidnight
import com.nexvora.scancad.capture.ui.theme.NexvoraTextPrimary
import com.nexvora.scancad.capture.ui.theme.NexvoraTextSecondary
import com.nexvora.scancad.capture.ui.theme.NexvoraWarnAmber
import java.io.File

/** Screen 2: Guided live CameraX capture screen with quality badges, grid, torch, exposure & focus. */
@Composable
fun CameraCaptureScreen(
    settings: CaptureSettings,
    onCaptured: (File, CaptureGuidance) -> Unit,
    onBack: () -> Unit,
) {
    val context = LocalContext.current
    val lifecycleOwner = LocalLifecycleOwner.current
    var hasPermission by remember {
        mutableStateOf(
            ContextCompat.checkSelfPermission(context, Manifest.permission.CAMERA) ==
                PackageManager.PERMISSION_GRANTED
        )
    }
    val permissionLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.RequestPermission()
    ) { granted -> hasPermission = granted }

    var guidance by remember { mutableStateOf(CaptureGuidance()) }
    var torchOn by remember { mutableStateOf(false) }
    var exposure by remember { mutableFloatStateOf(0f) }
    var errorMsg by remember { mutableStateOf<String?>(null) }
    val controller = remember { CameraXController(context) }

    LaunchedEffect(Unit) {
        if (!hasPermission) permissionLauncher.launch(Manifest.permission.CAMERA)
    }
    DisposableEffect(Unit) {
        onDispose { controller.shutdown() }
    }

    Column(modifier = Modifier.fillMaxSize().background(NexvoraMidnight)) {
        if (!hasPermission) {
            Column(
                modifier = Modifier.fillMaxSize().padding(24.dp),
                verticalArrangement = Arrangement.Center,
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                Text("Camera access needed", color = NexvoraTextPrimary, fontSize = 20.sp, fontWeight = FontWeight.Bold)
                Spacer(Modifier.height(8.dp))
                Text(
                    "Allow camera permission to photograph garment patterns offline on this phone.",
                    color = NexvoraTextSecondary,
                )
                Spacer(Modifier.height(16.dp))
                Button(onClick = { permissionLauncher.launch(Manifest.permission.CAMERA) }) {
                    Text("Grant Camera Permission")
                }
                Spacer(Modifier.height(8.dp))
                OutlinedButton(onClick = onBack) { Text("Back") }
            }
            return@Column
        }

        Box(modifier = Modifier.weight(1f).fillMaxWidth()) {
            AndroidView(
                modifier = Modifier
                    .fillMaxSize()
                    .pointerInput(Unit) {
                        detectTapGestures { offset ->
                            controller.tapToFocus(
                                offset.x / size.width.toFloat().coerceAtLeast(1f),
                                offset.y / size.height.toFloat().coerceAtLeast(1f),
                            )
                        }
                    },
                factory = { ctx ->
                    PreviewView(ctx).also { pv ->
                        controller.bind(
                            lifecycleOwner = lifecycleOwner,
                            previewView = pv,
                            onGuidance = { guidance = it },
                            onError = { errorMsg = it },
                        )
                    }
                },
            )

            if (settings.gridOverlayEnabled) {
                Canvas(modifier = Modifier.fillMaxSize()) {
                    val c = Color(0x66C5F568)
                    drawLine(c, Offset(size.width / 3f, 0f), Offset(size.width / 3f, size.height), 1.5f)
                    drawLine(c, Offset(2f * size.width / 3f, 0f), Offset(2f * size.width / 3f, size.height), 1.5f)
                    drawLine(c, Offset(0f, size.height / 3f), Offset(size.width, size.height / 3f), 1.5f)
                    drawLine(c, Offset(0f, 2f * size.height / 3f), Offset(size.width, 2f * size.height / 3f), 1.5f)
                }
            }

            // Top HUD status pill
            val statusColor = when {
                guidance.readyToCapture -> NexvoraLime
                guidance.calibrationStatus == CalibrationBadge.UNCALIBRATED -> NexvoraWarnAmber
                else -> NexvoraErrorCoral
            }
            Column(
                modifier = Modifier
                    .align(Alignment.TopStart)
                    .padding(12.dp)
                    .background(Color(0xCC101923), RoundedCornerShape(12.dp))
                    .padding(10.dp),
            ) {
                Text(
                    text = guidance.calibrationStatus.shortLabel,
                    color = statusColor,
                    fontWeight = FontWeight.SemiBold,
                    fontSize = 12.sp,
                )
                Text(
                    text = "Sharpness: ${"%.0f".format(guidance.sharpnessLaplacian)} • Markers: ${guidance.detectedArucoMarkers}",
                    color = NexvoraTextPrimary,
                    fontSize = 12.sp,
                )
                guidance.issues.firstOrNull()?.let { issue ->
                    Text(issue.headline, color = NexvoraWarnAmber, fontSize = 11.sp)
                }
                errorMsg?.let { Text(it, color = NexvoraErrorCoral, fontSize = 11.sp) }
            }

            IconButton(
                onClick = { torchOn = controller.toggleTorch() },
                modifier = Modifier
                    .align(Alignment.TopEnd)
                    .padding(12.dp)
                    .background(Color(0xCC101923), RoundedCornerShape(24.dp)),
            ) {
                Icon(
                    imageVector = if (torchOn) Icons.Default.FlashOn else Icons.Default.FlashOff,
                    contentDescription = "Toggle torch",
                    tint = if (torchOn) NexvoraLime else NexvoraTextPrimary,
                )
            }
        }

        Column(
            modifier = Modifier
                .fillMaxWidth()
                .background(NexvoraBlueGrey)
                .padding(horizontal = 16.dp, vertical = 12.dp),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text("Exposure", color = NexvoraTextSecondary, fontSize = 12.sp)
                Spacer(Modifier.width(8.dp))
                Slider(
                    value = exposure,
                    onValueChange = {
                        exposure = it
                        controller.setExposureCompensation(it.toInt())
                    },
                    valueRange = -4f..4f,
                    modifier = Modifier.weight(1f),
                )
            }
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                OutlinedButton(onClick = onBack) { Text("Cancel") }
                Button(onClick = {
                    val out = File(context.cacheDir, "capture_${System.currentTimeMillis()}.jpg")
                    controller.captureFullResolution(
                        outputFile = out,
                        onSaved = { saved -> onCaptured(saved, guidance) },
                        onError = { errorMsg = it },
                    )
                }) {
                    Icon(Icons.Default.CameraAlt, contentDescription = null)
                    Spacer(Modifier.width(6.dp))
                    Text("Capture Full-Res")
                }
            }
        }
    }
}

/** Screen 3: Preview captured photo, inspect quality/calibration status, retake, or save tagged piece. */
@Composable
fun CapturePreviewScreen(
    file: File?,
    guidance: CaptureGuidance,
    onRetake: () -> Unit,
    onSave: (String, PatternPieceKind, String) -> Unit,
) {
    var pieceName by remember { mutableStateOf("Front Bodice") }
    var selectedKind by remember { mutableStateOf(PatternPieceKind.FRONT_BODICE) }
    var notes by remember { mutableStateOf("") }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(NexvoraMidnight)
            .verticalScroll(rememberScrollState())
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Text("Review & Tag Capture", color = NexvoraTextPrimary, fontSize = 22.sp, fontWeight = FontWeight.Bold)
        Card(colors = CardDefaults.cardColors(containerColor = NexvoraGlassSurface)) {
            Column(modifier = Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Text(
                    "File: ${file?.name ?: "None"} (${(file?.length() ?: 0L) / 1024L} KB)",
                    color = NexvoraTextPrimary,
                )
                Text(
                    "Calibration: ${guidance.calibrationStatus.shortLabel}",
                    color = if (guidance.calibrationStatus == CalibrationBadge.MARKERS_DETECTED) NexvoraLime else NexvoraWarnAmber,
                    fontWeight = FontWeight.SemiBold,
                )
                if (guidance.calibrationStatus != CalibrationBadge.MARKERS_DETECTED) {
                    Text(
                        "UNCALIBRATED — Millimetre accuracy requires calibration target verification on scanCAD Desktop.",
                        color = NexvoraWarnAmber,
                        fontSize = 12.sp,
                    )
                }
                Text(
                    "Sharpness: ${"%.1f".format(guidance.sharpnessLaplacian)} • Markers: ${guidance.detectedArucoMarkers}",
                    color = NexvoraTextSecondary,
                    fontSize = 12.sp,
                )
            }
        }

        OutlinedTextField(
            value = pieceName,
            onValueChange = { pieceName = it },
            label = { Text("Piece Name") },
            modifier = Modifier.fillMaxWidth(),
        )
        Text("Pattern Piece Type", color = NexvoraTextSecondary, fontSize = 13.sp)
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            listOf(
                PatternPieceKind.FRONT_BODICE,
                PatternPieceKind.BACK_BODICE,
                PatternPieceKind.SLEEVE,
            ).forEach { kind ->
                FilterChip(
                    selected = selectedKind == kind,
                    onClick = {
                        selectedKind = kind
                        pieceName = kind.label
                    },
                    label = { Text(kind.label, fontSize = 11.sp) },
                )
            }
        }
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            listOf(
                PatternPieceKind.COLLAR,
                PatternPieceKind.TROUSER_FRONT,
                PatternPieceKind.POCKET,
            ).forEach { kind ->
                FilterChip(
                    selected = selectedKind == kind,
                    onClick = {
                        selectedKind = kind
                        pieceName = kind.label
                    },
                    label = { Text(kind.label, fontSize = 11.sp) },
                )
            }
        }
        OutlinedTextField(
            value = notes,
            onValueChange = { notes = it },
            label = { Text("Notes (optional)") },
            modifier = Modifier.fillMaxWidth(),
        )
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            OutlinedButton(onClick = onRetake) { Text("Retake") }
            Button(onClick = { onSave(pieceName, selectedKind, notes) }, enabled = file != null) {
                Text("Save Original Offline")
            }
        }
    }
}
