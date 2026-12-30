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
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.nexvora.scancad.capture.model.CaptureProject
import com.nexvora.scancad.capture.model.PairedDesktop
import com.nexvora.scancad.capture.model.PairingOffer
import com.nexvora.scancad.capture.model.TransferJob
import com.nexvora.scancad.capture.model.TransferState
import com.nexvora.scancad.capture.rust.ScanCadNative
import com.nexvora.scancad.capture.ui.theme.NexvoraErrorCoral
import com.nexvora.scancad.capture.ui.theme.NexvoraGlassSurface
import com.nexvora.scancad.capture.ui.theme.NexvoraLime
import com.nexvora.scancad.capture.ui.theme.NexvoraMidnight
import com.nexvora.scancad.capture.ui.theme.NexvoraTextPrimary
import com.nexvora.scancad.capture.ui.theme.NexvoraTextSecondary
import com.nexvora.scancad.capture.ui.theme.NexvoraWarnAmber

/** Screen 8: Desktop pairing via scancad-pair://v1 QR URI or manual IP/port/code. */
@Composable
fun PairingScreen(
    onSubmitOffer: (PairingOffer) -> Unit,
    onOpenStatus: () -> Unit,
) {
    var uriText by remember { mutableStateOf("") }
    var host by remember { mutableStateOf("192.168.1.100") }
    var port by remember { mutableStateOf("47812") }
    var code by remember { mutableStateOf("") }
    var tlsPin by remember { mutableStateOf("") }
    var feedback by remember { mutableStateOf<String?>(null) }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(NexvoraMidnight)
            .verticalScroll(rememberScrollState())
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Text("Pair with scanCAD Desktop", color = NexvoraTextPrimary, fontSize = 22.sp, fontWeight = FontWeight.Bold)
        Text(
            "The desktop receiver is disabled by default and always asks you to click Approve on your PC before pairing.",
            color = NexvoraTextSecondary,
            fontSize = 13.sp,
        )
        OutlinedTextField(
            value = uriText,
            onValueChange = { uriText = it },
            label = { Text("Paste scancad-pair://v1 QR URI") },
            modifier = Modifier.fillMaxWidth(),
        )
        Button(onClick = {
            ScanCadNative.parsePairingUri(uriText)
                .onSuccess {
                    feedback = "Parsed offer for ${it.desktopName} (${it.host}:${it.port})"
                    onSubmitOffer(it)
                }
                .onFailure { feedback = it.message ?: "Invalid pairing URI" }
        }) {
            Text("Parse QR URI & Request Pairing")
        }

        Text("Or enter manually", color = NexvoraTextPrimary, fontWeight = FontWeight.SemiBold)
        OutlinedTextField(value = host, onValueChange = { host = it }, label = { Text("Desktop IP / Host") }, modifier = Modifier.fillMaxWidth())
        OutlinedTextField(value = port, onValueChange = { port = it }, label = { Text("Port") }, modifier = Modifier.fillMaxWidth())
        OutlinedTextField(value = code, onValueChange = { code = it }, label = { Text("6-digit Pairing Code") }, modifier = Modifier.fillMaxWidth())
        OutlinedTextField(
            value = tlsPin,
            onValueChange = { tlsPin = it },
            label = { Text("TLS Certificate SHA-256 Pin (64 hex chars)") },
            modifier = Modifier.fillMaxWidth(),
        )
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Button(onClick = {
                val p = port.toIntOrNull()
                val normalizedPin = tlsPin.trim().lowercase()
                if (p == null || p !in 1..65535 || code.length != 6 || !code.all(Char::isDigit)) {
                    feedback = "Enter a valid port and 6-digit numeric pairing code."
                } else if (normalizedPin.length != 64 || !normalizedPin.all { it in "0123456789abcdef" }) {
                    feedback = "Enter the 64-hex TLS certificate SHA-256 fingerprint shown on scanCAD Desktop."
                } else {
                    onSubmitOffer(
                        PairingOffer(
                            protocolVersion = "scancad-transfer/v1",
                            desktopId = "manual",
                            desktopName = host.trim(),
                            host = host.trim(),
                            port = p,
                            pairingCode = code,
                            tlsFingerprintSha256 = normalizedPin,
                            expiresAtUnix = (System.currentTimeMillis() / 1000L) + 300L,
                        ),
                    )
                }
            }) { Text("Send Request") }
            OutlinedButton(onClick = onOpenStatus) { Text("Status") }
        }
        feedback?.let { Text(it, color = NexvoraWarnAmber, fontSize = 13.sp) }
    }
}

/** Screen 9: Pairing approval & trusted desktop fingerprint screen. */
@Composable
fun PairingStatusScreen(
    pairedDesktop: PairedDesktop?,
    pendingMessage: String?,
    onForget: () -> Unit,
    onBack: () -> Unit,
) {
    Column(
        modifier = Modifier.fillMaxSize().background(NexvoraMidnight).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Text("Pairing Status", color = NexvoraTextPrimary, fontSize = 22.sp, fontWeight = FontWeight.Bold)
        Card(colors = CardDefaults.cardColors(containerColor = NexvoraGlassSurface)) {
            Column(modifier = Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                if (pairedDesktop != null) {
                    Text("Paired: ${pairedDesktop.desktopName}", color = NexvoraLime, fontWeight = FontWeight.SemiBold)
                    Text("${pairedDesktop.host}:${pairedDesktop.port}", color = NexvoraTextPrimary)
                    Text(
                        "TLS Pin: ${pairedDesktop.tlsFingerprintSha256.ifEmpty { "(Configured during native TLS bind)" }}",
                        color = NexvoraTextSecondary,
                        fontSize = 12.sp,
                    )
                } else {
                    Text(pendingMessage ?: "No desktop paired yet. Offline capture still works normally.", color = NexvoraTextSecondary)
                }
            }
        }
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            if (pairedDesktop != null) {
                OutlinedButton(onClick = onForget) { Text("Unpair Desktop") }
            }
            Button(onClick = onBack) { Text("Back") }
        }
    }
}

/** Screen 10: Active transfer queue with Retry & Cancel controls. */
@Composable
fun TransferQueueScreen(
    jobs: List<TransferJob>,
    onRetry: (String) -> Unit,
    onCancel: (String) -> Unit,
    onOpenHistory: () -> Unit,
) {
    Column(
        modifier = Modifier.fillMaxSize().background(NexvoraMidnight).verticalScroll(rememberScrollState()).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            Text("Transfer Queue", color = NexvoraTextPrimary, fontSize = 22.sp, fontWeight = FontWeight.Bold)
            OutlinedButton(onClick = onOpenHistory) { Text("History") }
        }
        if (jobs.isEmpty()) {
            Text("No pending uploads. Originals remain safely stored on this device.", color = NexvoraTextSecondary)
        } else {
            jobs.forEach { job ->
                Card(colors = CardDefaults.cardColors(containerColor = NexvoraGlassSurface), modifier = Modifier.fillMaxWidth()) {
                    Column(modifier = Modifier.padding(12.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                        Text(job.pieceName, color = NexvoraTextPrimary, fontWeight = FontWeight.SemiBold)
                        val stColor = when (job.state) {
                            TransferState.COMPLETED -> NexvoraLime
                            TransferState.FAILED, TransferState.CANCELLED -> NexvoraErrorCoral
                            else -> NexvoraWarnAmber
                        }
                        Text("${job.state} • Attempts: ${job.attempts}", color = stColor, fontSize = 12.sp)
                        if (job.message.isNotEmpty()) Text(job.message, color = NexvoraTextSecondary, fontSize = 12.sp)
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            if (job.state == TransferState.FAILED || job.state == TransferState.CANCELLED) {
                                Button(onClick = { onRetry(job.jobId) }) { Text("Retry") }
                            }
                            if (job.state != TransferState.COMPLETED && job.state != TransferState.CANCELLED) {
                                OutlinedButton(onClick = { onCancel(job.jobId) }) { Text("Cancel") }
                            }
                        }
                    }
                }
            }
        }
    }
}

/** Screen 11: Transfer history audit log. */
@Composable
fun TransferHistoryScreen(jobs: List<TransferJob>) {
    Column(
        modifier = Modifier.fillMaxSize().background(NexvoraMidnight).verticalScroll(rememberScrollState()).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Text("Transfer History", color = NexvoraTextPrimary, fontSize = 22.sp, fontWeight = FontWeight.Bold)
        val completed = jobs.filter {
            it.state == TransferState.COMPLETED || it.state == TransferState.FAILED || it.state == TransferState.CANCELLED
        }
        if (completed.isEmpty()) {
            Text("No finished transfers yet.", color = NexvoraTextSecondary)
        } else {
            completed.forEach { job ->
                Card(colors = CardDefaults.cardColors(containerColor = NexvoraGlassSurface), modifier = Modifier.fillMaxWidth()) {
                    Column(modifier = Modifier.padding(12.dp)) {
                        Text("${job.pieceName} — ${job.state}", color = NexvoraTextPrimary, fontWeight = FontWeight.SemiBold)
                        Text("SHA-256: ${job.sha256.take(16)}…", color = NexvoraTextSecondary, fontSize = 12.sp)
                    }
                }
            }
        }
    }
}

/** Screen 12: Offline .scancadcap.zip package exporter for USB / MTP / share sheet transfer. */
@Composable
fun PackageExportScreen(
    projects: List<CaptureProject>,
    lastExportMessage: String?,
    onExportProject: (String) -> Unit,
) {
    Column(
        modifier = Modifier.fillMaxSize().background(NexvoraMidnight).verticalScroll(rememberScrollState()).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Text("Offline Package Export", color = NexvoraTextPrimary, fontSize = 22.sp, fontWeight = FontWeight.Bold)
        Text(
            "Creates a checksum-verified .scancadcap.zip bundle you can copy to scanCAD Desktop over USB or any local share without Wi-Fi pairing.",
            color = NexvoraTextSecondary,
            fontSize = 13.sp,
        )
        projects.forEach { proj ->
            Card(colors = CardDefaults.cardColors(containerColor = NexvoraGlassSurface), modifier = Modifier.fillMaxWidth()) {
                Row(
                    modifier = Modifier.fillMaxWidth().padding(12.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Column {
                        Text(proj.name, color = NexvoraTextPrimary, fontWeight = FontWeight.SemiBold)
                        Text("${proj.captures.size} capture(s)", color = NexvoraTextSecondary, fontSize = 12.sp)
                    }
                    Button(onClick = { onExportProject(proj.projectId) }) { Text("Export ZIP") }
                }
            }
        }
        lastExportMessage?.let { Text(it, color = NexvoraLime, fontSize = 13.sp) }
    }
}
