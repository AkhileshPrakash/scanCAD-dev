package com.nexvora.scancad.capture.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.nexvora.scancad.capture.BuildConfig
import com.nexvora.scancad.capture.model.CaptureItem
import com.nexvora.scancad.capture.model.CaptureProject
import com.nexvora.scancad.capture.model.CaptureSettings
import com.nexvora.scancad.capture.model.PairedDesktop
import com.nexvora.scancad.capture.rust.ScanCadNative
import com.nexvora.scancad.capture.ui.theme.NexvoraErrorCoral
import com.nexvora.scancad.capture.ui.theme.NexvoraGlassSurface
import com.nexvora.scancad.capture.ui.theme.NexvoraLime
import com.nexvora.scancad.capture.ui.theme.NexvoraMidnight
import com.nexvora.scancad.capture.ui.theme.NexvoraTextPrimary
import com.nexvora.scancad.capture.ui.theme.NexvoraTextSecondary
import com.nexvora.scancad.capture.ui.theme.NexvoraWarnAmber

/** Screen 1: Home Bento dashboard. */
@Composable
fun HomeScreen(
    projectCount: Int,
    captureCount: Int,
    pairedDesktop: PairedDesktop?,
    onStartCapture: () -> Unit,
    onOpenProjects: () -> Unit,
    onOpenPairing: () -> Unit,
    onOpenQueue: () -> Unit,
    onOpenExport: () -> Unit,
    onOpenCalibration: () -> Unit,
    onOpenDuplicates: () -> Unit,
) {
    Column(
        modifier = Modifier.fillMaxSize().background(NexvoraMidnight).verticalScroll(rememberScrollState()).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Text("scanCAD Capture", color = NexvoraTextPrimary, fontSize = 26.sp, fontWeight = FontWeight.Bold)
        Text("Offline garment-pattern photography by Nexvora", color = NexvoraTextSecondary, fontSize = 13.sp)

        Card(colors = CardDefaults.cardColors(containerColor = NexvoraGlassSurface), modifier = Modifier.fillMaxWidth()) {
            Column(modifier = Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Text("$projectCount Projects • $captureCount Originals Saved", color = NexvoraLime, fontWeight = FontWeight.SemiBold)
                Text(
                    pairedDesktop?.let { "Paired with ${it.desktopName}" } ?: "Standalone offline mode (no desktop required to capture)",
                    color = NexvoraTextSecondary,
                    fontSize = 13.sp,
                )
            }
        }

        Button(onClick = onStartCapture, modifier = Modifier.fillMaxWidth()) {
            Text("Start Guided Capture")
        }
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedButton(onClick = onOpenProjects, modifier = Modifier.weight(1f)) { Text("Projects") }
            OutlinedButton(onClick = onOpenPairing, modifier = Modifier.weight(1f)) { Text("Pair PC") }
        }
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedButton(onClick = onOpenQueue, modifier = Modifier.weight(1f)) { Text("Queue") }
            OutlinedButton(onClick = onOpenExport, modifier = Modifier.weight(1f)) { Text("Export ZIP") }
        }
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedButton(onClick = onOpenCalibration, modifier = Modifier.weight(1f)) { Text("Calibration") }
            OutlinedButton(onClick = onOpenDuplicates, modifier = Modifier.weight(1f)) { Text("Duplicates") }
        }
    }
}

/** Screen 4: Projects list with search & create. */
@Composable
fun ProjectsScreen(
    projects: List<CaptureProject>,
    onCreateProject: (String, String) -> Unit,
    onSelectProject: (String) -> Unit,
) {
    var query by remember { mutableStateOf("") }
    var newName by remember { mutableStateOf("") }
    var newStyle by remember { mutableStateOf("") }

    Column(
        modifier = Modifier.fillMaxSize().background(NexvoraMidnight).verticalScroll(rememberScrollState()).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Text("Projects", color = NexvoraTextPrimary, fontSize = 22.sp, fontWeight = FontWeight.Bold)
        OutlinedTextField(value = query, onValueChange = { query = it }, label = { Text("Search projects") }, modifier = Modifier.fillMaxWidth())
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp), modifier = Modifier.fillMaxWidth()) {
            OutlinedTextField(value = newName, onValueChange = { newName = it }, label = { Text("New project name") }, modifier = Modifier.weight(1f))
            OutlinedTextField(value = newStyle, onValueChange = { newStyle = it }, label = { Text("Style") }, modifier = Modifier.weight(0.7f))
        }
        Button(onClick = {
            if (newName.isNotBlank()) {
                onCreateProject(newName, newStyle)
                newName = ""
                newStyle = ""
            }
        }) { Text("Create Offline Project") }

        val filtered = projects.filter {
            query.isBlank() || it.name.contains(query, ignoreCase = true) || it.garmentStyle.contains(query, ignoreCase = true)
        }
        filtered.forEach { proj ->
            Card(colors = CardDefaults.cardColors(containerColor = NexvoraGlassSurface), modifier = Modifier.fillMaxWidth()) {
                Row(
                    modifier = Modifier.fillMaxWidth().padding(12.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Column {
                        Text(proj.name, color = NexvoraTextPrimary, fontWeight = FontWeight.SemiBold)
                        Text("${proj.garmentStyle.ifEmpty { "Garment" }} • ${proj.captures.size} piece(s)", color = NexvoraTextSecondary, fontSize = 12.sp)
                    }
                    OutlinedButton(onClick = { onSelectProject(proj.projectId) }) { Text("Open") }
                }
            }
        }
    }
}

/** Screen 5: Project detail & pattern pieces. */
@Composable
fun ProjectDetailScreen(
    project: CaptureProject?,
    onCaptureIntoProject: () -> Unit,
    onInspectCapture: (CaptureItem) -> Unit,
    onQueueAll: () -> Unit,
    onExportPackage: () -> Unit,
) {
    Column(
        modifier = Modifier.fillMaxSize().background(NexvoraMidnight).verticalScroll(rememberScrollState()).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        if (project == null) {
            Text("Project not found.", color = NexvoraTextSecondary)
            return@Column
        }
        Text(project.name, color = NexvoraTextPrimary, fontSize = 22.sp, fontWeight = FontWeight.Bold)
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Button(onClick = onCaptureIntoProject) { Text("Capture Piece") }
            OutlinedButton(onClick = onQueueAll) { Text("Queue Sync") }
            OutlinedButton(onClick = onExportPackage) { Text("Export ZIP") }
        }
        project.captures.forEach { cap ->
            Card(colors = CardDefaults.cardColors(containerColor = NexvoraGlassSurface), modifier = Modifier.fillMaxWidth()) {
                Row(
                    modifier = Modifier.fillMaxWidth().padding(12.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Column {
                        Text("${cap.pieceName} (${cap.pieceKind.label})", color = NexvoraTextPrimary, fontWeight = FontWeight.SemiBold)
                        Text("${cap.calibrationBadge.shortLabel} • ${cap.byteLen / 1024L} KB", color = NexvoraTextSecondary, fontSize = 12.sp)
                    }
                    OutlinedButton(onClick = { onInspectCapture(cap) }) { Text("Inspect") }
                }
            }
        }
    }
}

/** Screen 6: Single capture metadata inspector & confirm-gated delete. */
@Composable
fun PieceInspectorScreen(
    item: CaptureItem?,
    onDeleteConfirmed: () -> Unit,
    onBack: () -> Unit,
) {
    var confirmArmed by remember { mutableStateOf(false) }
    Column(
        modifier = Modifier.fillMaxSize().background(NexvoraMidnight).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Text("Capture Inspector", color = NexvoraTextPrimary, fontSize = 22.sp, fontWeight = FontWeight.Bold)
        if (item == null) {
            Text("Capture not selected.", color = NexvoraTextSecondary)
            return@Column
        }
        Card(colors = CardDefaults.cardColors(containerColor = NexvoraGlassSurface), modifier = Modifier.fillMaxWidth()) {
            Column(modifier = Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Text(item.pieceName, color = NexvoraTextPrimary, fontWeight = FontWeight.SemiBold)
                Text("Type: ${item.pieceKind.label}", color = NexvoraTextSecondary)
                Text("Resolution: ${item.width}x${item.height} (EXIF ${item.exifOrientation})", color = NexvoraTextSecondary)
                Text("Calibration: ${item.calibrationBadge.shortLabel}", color = NexvoraWarnAmber)
                Text("SHA-256: ${item.sha256}", color = NexvoraTextSecondary, fontSize = 11.sp)
                Text("Size: ${item.byteLen} bytes (original preserved untouched)", color = NexvoraTextSecondary, fontSize = 12.sp)
            }
        }
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedButton(onClick = onBack) { Text("Back") }
            if (!confirmArmed) {
                OutlinedButton(onClick = { confirmArmed = true }) { Text("Delete…", color = NexvoraErrorCoral) }
            } else {
                Button(onClick = onDeleteConfirmed) { Text("Confirm Delete") }
            }
        }
    }
}

/** Screen 7: Exact SHA-256 duplicate review (never auto-deletes). */
@Composable
fun DuplicatesScreen(groups: Map<String, List<Pair<String, CaptureItem>>>) {
    Column(
        modifier = Modifier.fillMaxSize().background(NexvoraMidnight).verticalScroll(rememberScrollState()).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Text("Duplicate Review", color = NexvoraTextPrimary, fontSize = 22.sp, fontWeight = FontWeight.Bold)
        Text("Exact duplicates detected by SHA-256. Nothing is ever deleted automatically.", color = NexvoraTextSecondary, fontSize = 13.sp)
        if (groups.isEmpty()) {
            Text("No exact duplicate captures found.", color = NexvoraLime)
        } else {
            groups.forEach { (hash, list) ->
                Card(colors = CardDefaults.cardColors(containerColor = NexvoraGlassSurface), modifier = Modifier.fillMaxWidth()) {
                    Column(modifier = Modifier.padding(12.dp)) {
                        Text("${list.size} copies • ${hash.take(16)}…", color = NexvoraWarnAmber, fontWeight = FontWeight.SemiBold)
                        list.forEach { (pid, item) ->
                            Text("• $pid / ${item.pieceName}", color = NexvoraTextSecondary, fontSize = 12.sp)
                        }
                    }
                }
            }
        }
    }
}

/** Screen 13: Calibration guide & honest scale-verification tips. */
@Composable
fun CalibrationGuideScreen() {
    Column(
        modifier = Modifier.fillMaxSize().background(NexvoraMidnight).verticalScroll(rememberScrollState()).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Text("Calibration Guide", color = NexvoraTextPrimary, fontSize = 22.sp, fontWeight = FontWeight.Bold)
        Card(colors = CardDefaults.cardColors(containerColor = NexvoraGlassSurface), modifier = Modifier.fillMaxWidth()) {
            Column(modifier = Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Text("1. Print the DICT_4X4_50 ChArUco board at 100% scale from scanCAD Desktop.", color = NexvoraTextPrimary)
                Text("2. Verify square size with a physical steel ruler before shooting.", color = NexvoraTextPrimary)
                Text("3. Lay the pattern piece completely flat next to the board on a contrasting matte surface.", color = NexvoraTextPrimary)
                Text("4. Hold the phone parallel to the table with even, shadow-free lighting.", color = NexvoraTextPrimary)
                Text("5. Uncalibrated photos are always labeled UNCALIBRATED — never rely on pixel ratios for factory cutting.", color = NexvoraWarnAmber, fontSize = 12.sp)
            }
        }
    }
}

/** Screen 14: User settings. */
@Composable
fun SettingsScreen(
    settings: CaptureSettings,
    onOpenDiagnostics: () -> Unit,
    onOpenAbout: () -> Unit,
    onChange: (CaptureSettings) -> Unit,
) {
    Column(
        modifier = Modifier.fillMaxSize().background(NexvoraMidnight).verticalScroll(rememberScrollState()).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Text("Settings", color = NexvoraTextPrimary, fontSize = 22.sp, fontWeight = FontWeight.Bold)
        SettingRow("Grid overlay", settings.gridOverlayEnabled) { onChange(settings.copy(gridOverlayEnabled = it)) }
        SettingRow("Prefer landscape guide", settings.preferLandscapeGuide) { onChange(settings.copy(preferLandscapeGuide = it)) }
        SettingRow("Require calibration markers", settings.requireCalibrationMarkers) { onChange(settings.copy(requireCalibrationMarkers = it)) }
        SettingRow("Wi-Fi only background sync", settings.useWifiOnlyForSync) { onChange(settings.copy(useWifiOnlyForSync = it)) }
        SettingRow("Haptic shutter feedback", settings.hapticShutterEnabled) { onChange(settings.copy(hapticShutterEnabled = it)) }
        Row(modifier = Modifier.fillMaxWidth().padding(top = 12.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedButton(onClick = onOpenDiagnostics, modifier = Modifier.weight(1f)) { Text("Diagnostics") }
            OutlinedButton(onClick = onOpenAbout, modifier = Modifier.weight(1f)) { Text("About") }
        }
    }
}

@Composable
private fun SettingRow(label: String, checked: Boolean, onToggle: (Boolean) -> Unit) {
    Row(
        modifier = Modifier.fillMaxWidth().padding(vertical = 4.dp),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(label, color = NexvoraTextPrimary)
        Switch(checked = checked, onCheckedChange = onToggle)
    }
}

/** Screen 15: Diagnostics screen. */
@Composable
fun DiagnosticsScreen(projectCount: Int, captureCount: Int) {
    Column(
        modifier = Modifier.fillMaxSize().background(NexvoraMidnight).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Text("Diagnostics", color = NexvoraTextPrimary, fontSize = 22.sp, fontWeight = FontWeight.Bold)
        Card(colors = CardDefaults.cardColors(containerColor = NexvoraGlassSurface), modifier = Modifier.fillMaxWidth()) {
            Column(modifier = Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Text("App Version: ${BuildConfig.VERSION_NAME}", color = NexvoraTextPrimary)
                Text("Native Rust JNI: ${if (ScanCadNative.nativeLoaded) "Loaded" else "Not loaded (JVM/source mode)"}", color = if (ScanCadNative.nativeLoaded) NexvoraLime else NexvoraWarnAmber)
                Text("Offline Store: $projectCount project(s), $captureCount capture(s)", color = NexvoraTextSecondary)
                Text("Protocol: scancad-transfer/v1", color = NexvoraTextSecondary)
                Text("Cloud Uploads / Ads / Telemetry: Disabled (none compiled)", color = NexvoraLime, fontSize = 12.sp)
            }
        }
    }
}

/** Screen 16: About & honest limitations screen. */
@Composable
fun AboutScreen() {
    Column(
        modifier = Modifier.fillMaxSize().background(NexvoraMidnight).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Text("About scanCAD Capture", color = NexvoraTextPrimary, fontSize = 22.sp, fontWeight = FontWeight.Bold)
        Text("scanCAD Capture by Nexvora — Apache-2.0", color = NexvoraLime)
        Text(
            "Local-first garment-pattern capture companion for scanCAD Desktop (Windows & Ubuntu). " +
                "All photos stay on your device unless you explicitly pair with a desktop or export a .scancadcap.zip package.",
            color = NexvoraTextSecondary,
        )
        Text(
            "Honest status: Android APK build, emulator tests, and physical Samsung Galaxy M20 camera testing must be completed on a local host with Android SDK/NDK installed. No factory-accuracy claim is made before ruler & Optitex PDS 25 verification.",
            color = NexvoraWarnAmber,
            fontSize = 12.sp,
        )
    }
}
