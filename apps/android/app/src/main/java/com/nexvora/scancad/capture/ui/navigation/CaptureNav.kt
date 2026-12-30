package com.nexvora.scancad.capture.ui.navigation

import android.os.Build
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.CameraAlt
import androidx.compose.material.icons.filled.Folder
import androidx.compose.material.icons.filled.Home
import androidx.compose.material.icons.filled.Link
import androidx.compose.material.icons.filled.Settings
import androidx.compose.material3.Icon
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import com.nexvora.scancad.capture.model.CaptureGuidance
import com.nexvora.scancad.capture.model.CaptureItem
import com.nexvora.scancad.capture.model.CaptureSettings
import com.nexvora.scancad.capture.model.PairingOffer
import com.nexvora.scancad.capture.model.TransferJob
import com.nexvora.scancad.capture.model.TransferState
import com.nexvora.scancad.capture.network.PairingManager
import com.nexvora.scancad.capture.network.PairingPollResult
import com.nexvora.scancad.capture.network.TransferClient
import com.nexvora.scancad.capture.network.TransferHttpException
import com.nexvora.scancad.capture.network.TransferWorker
import com.nexvora.scancad.capture.storage.OfflineProjectStore
import com.nexvora.scancad.capture.ui.screens.AboutScreen
import com.nexvora.scancad.capture.ui.screens.CalibrationGuideScreen
import com.nexvora.scancad.capture.ui.screens.CameraCaptureScreen
import com.nexvora.scancad.capture.ui.screens.CapturePreviewScreen
import com.nexvora.scancad.capture.ui.screens.DiagnosticsScreen
import com.nexvora.scancad.capture.ui.screens.DuplicatesScreen
import com.nexvora.scancad.capture.ui.screens.HomeScreen
import com.nexvora.scancad.capture.ui.screens.PackageExportScreen
import com.nexvora.scancad.capture.ui.screens.PairingScreen
import com.nexvora.scancad.capture.ui.screens.PairingStatusScreen
import com.nexvora.scancad.capture.ui.screens.PieceInspectorScreen
import com.nexvora.scancad.capture.ui.screens.ProjectDetailScreen
import com.nexvora.scancad.capture.ui.screens.ProjectsScreen
import com.nexvora.scancad.capture.ui.screens.SettingsScreen
import com.nexvora.scancad.capture.ui.screens.TransferHistoryScreen
import com.nexvora.scancad.capture.ui.screens.TransferQueueScreen
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.File
import java.security.cert.CertificateException
import javax.net.ssl.SSLException

enum class CaptureRoute {
    HOME,
    CAMERA_CAPTURE,
    CAPTURE_PREVIEW,
    PROJECTS,
    PROJECT_DETAIL,
    PIECE_INSPECTOR,
    DUPLICATES,
    PAIRING,
    PAIRING_STATUS,
    TRANSFER_QUEUE,
    TRANSFER_HISTORY,
    PACKAGE_EXPORT,
    CALIBRATION_GUIDE,
    SETTINGS,
    DIAGNOSTICS,
    ABOUT,
}

@Composable
fun CaptureAppShell() {
    val context = LocalContext.current
    val appContext = remember(context) { context.applicationContext }
    val store = remember(appContext) { OfflineProjectStore(File(appContext.filesDir, "projects")) }
    val pairingManager = remember(appContext) { PairingManager.create(appContext) }
    val transferClient = remember { TransferClient() }
    val scope = rememberCoroutineScope()

    var route by remember { mutableStateOf(CaptureRoute.HOME) }
    var projects by remember { mutableStateOf(store.listProjects()) }
    var activeProjectId by remember { mutableStateOf(projects.firstOrNull()?.projectId) }
    var pairedDesktop by remember { mutableStateOf(pairingManager.pairedDesktop) }
    var inspectedItem by remember { mutableStateOf<CaptureItem?>(null) }
    var pendingFile by remember { mutableStateOf<File?>(null) }
    var pendingGuidance by remember { mutableStateOf(CaptureGuidance()) }
    var settings by remember { mutableStateOf(CaptureSettings()) }
    var lastExportMsg by remember { mutableStateOf<String?>(null) }
    var pendingPairMsg by remember { mutableStateOf<String?>(null) }
    var activePairingJob by remember { mutableStateOf<Job?>(null) }
    val jobs = remember { mutableStateListOf<TransferJob>() }

    fun refreshProjects() {
        store.reload()
        projects = store.listProjects()
        if (activeProjectId == null) activeProjectId = projects.firstOrNull()?.projectId
    }

    fun startPairingPoll(offer: PairingOffer, sendInitialRequest: Boolean) {
        activePairingJob?.cancel()
        val pin = offer.tlsFingerprintSha256.trim().lowercase()
        if (pin.length != 64 || !pin.all { it in "0123456789abcdef" }) {
            pendingPairMsg = "Missing or invalid 64-hex TLS certificate SHA-256 pin. Refusing unpinned pairing."
            route = CaptureRoute.PAIRING_STATUS
            return
        }
        val now = System.currentTimeMillis() / 1000L
        if (now > offer.expiresAtUnix) {
            pairingManager.clearPendingOffer()
            pendingPairMsg = "Pairing code expired. Generate a fresh code on scanCAD Desktop."
            route = CaptureRoute.PAIRING_STATUS
            return
        }

        pairingManager.savePendingOffer(offer)
        pendingPairMsg = "Connecting securely to ${offer.desktopName} (${offer.host}:${offer.port})…"
        route = CaptureRoute.PAIRING_STATUS

        activePairingJob = scope.launch {
            val deviceId = pairingManager.deviceId
            val deviceName = "${Build.MANUFACTURER} ${Build.MODEL}".trim().ifEmpty { "Android Device" }

            if (sendInitialRequest) {
                val reqResult = withContext(Dispatchers.IO) {
                    transferClient.requestPairing(offer, deviceId, deviceName)
                }
                val reqErr = reqResult.exceptionOrNull()
                if (reqErr != null) {
                    pairingManager.clearPendingOffer()
                    pendingPairMsg = formatConnectivityError("Pairing request failed", reqErr)
                    return@launch
                }
                pendingPairMsg = "Waiting for explicit approval on ${offer.desktopName}…"
            } else {
                pendingPairMsg = "Resumed waiting for desktop approval on ${offer.desktopName}…"
            }

            while (System.currentTimeMillis() / 1000L <= offer.expiresAtUnix) {
                val pollRes = withContext(Dispatchers.IO) {
                    transferClient.pollPairingStatus(offer, deviceId)
                }
                val pollErr = pollRes.exceptionOrNull()
                if (pollErr != null) {
                    if (pollErr is TransferHttpException && pollErr.statusCode == 404) {
                        pairingManager.clearPendingOffer()
                        pendingPairMsg = "Pairing session not found or already consumed. Start a new pairing request."
                        return@launch
                    }
                    if (pollErr is CertificateException || pollErr is SSLException ||
                        (pollErr is TransferHttpException && pollErr.statusCode in listOf(401, 403, 429))
                    ) {
                        pairingManager.clearPendingOffer()
                        pendingPairMsg = formatConnectivityError("Pairing blocked", pollErr)
                        return@launch
                    }
                    pendingPairMsg = "Waiting for desktop (${pollErr.message ?: "retrying"})…"
                    delay(2_500L)
                    continue
                }
                when (val value = pollRes.getOrNull()) {
                    is PairingPollResult.Approved -> {
                        pairingManager.savePaired(value.desktop)
                        pairedDesktop = value.desktop
                        pendingPairMsg = null
                        return@launch
                    }
                    is PairingPollResult.Denied -> {
                        pairingManager.clearPendingOffer()
                        pendingPairMsg = "Pairing denied: ${value.reason}"
                        return@launch
                    }
                    PairingPollResult.Pending, null -> {
                        delay(2_000L)
                    }
                }
            }
            pairingManager.clearPendingOffer()
            pendingPairMsg = "Pairing timed out before desktop approval. Rotate code on desktop and retry."
        }
    }

    // Resume unexpired pending pairing session after app rotation or process termination.
    LaunchedEffect(Unit) {
        if (pairedDesktop == null) {
            pairingManager.loadActivePendingOffer()?.let { savedOffer ->
                startPairingPoll(savedOffer, sendInitialRequest = false)
            }
        }
    }

    // Always cancel polling coroutine when the composable leaves the tree.
    DisposableEffect(Unit) {
        onDispose {
            activePairingJob?.cancel()
            activePairingJob = null
        }
    }

    val totalCaptures = projects.sumOf { it.captures.size }

    Scaffold(
        bottomBar = {
            if (route != CaptureRoute.CAMERA_CAPTURE) {
                NavigationBar {
                    NavigationBarItem(
                        selected = route == CaptureRoute.HOME,
                        onClick = { route = CaptureRoute.HOME },
                        icon = { Icon(Icons.Default.Home, contentDescription = "Home") },
                        label = { Text("Home") },
                    )
                    NavigationBarItem(
                        selected = route == CaptureRoute.PROJECTS || route == CaptureRoute.PROJECT_DETAIL,
                        onClick = {
                            refreshProjects()
                            route = CaptureRoute.PROJECTS
                        },
                        icon = { Icon(Icons.Default.Folder, contentDescription = "Projects") },
                        label = { Text("Projects") },
                    )
                    NavigationBarItem(
                        selected = false,
                        onClick = { route = CaptureRoute.CAMERA_CAPTURE },
                        icon = { Icon(Icons.Default.CameraAlt, contentDescription = "Capture") },
                        label = { Text("Capture") },
                    )
                    NavigationBarItem(
                        selected = route == CaptureRoute.PAIRING || route == CaptureRoute.PAIRING_STATUS || route == CaptureRoute.TRANSFER_QUEUE,
                        onClick = { route = CaptureRoute.PAIRING },
                        icon = { Icon(Icons.Default.Link, contentDescription = "Sync") },
                        label = { Text("Sync") },
                    )
                    NavigationBarItem(
                        selected = route == CaptureRoute.SETTINGS,
                        onClick = { route = CaptureRoute.SETTINGS },
                        icon = { Icon(Icons.Default.Settings, contentDescription = "Settings") },
                        label = { Text("Settings") },
                    )
                }
            }
        },
    ) { padding ->
        androidx.compose.foundation.layout.Box(modifier = Modifier.padding(padding)) {
            when (route) {
                CaptureRoute.HOME -> HomeScreen(
                    projectCount = projects.size,
                    captureCount = totalCaptures,
                    pairedDesktop = pairedDesktop,
                    onStartCapture = { route = CaptureRoute.CAMERA_CAPTURE },
                    onOpenProjects = {
                        refreshProjects()
                        route = CaptureRoute.PROJECTS
                    },
                    onOpenPairing = { route = CaptureRoute.PAIRING },
                    onOpenQueue = { route = CaptureRoute.TRANSFER_QUEUE },
                    onOpenExport = { route = CaptureRoute.PACKAGE_EXPORT },
                    onOpenCalibration = { route = CaptureRoute.CALIBRATION_GUIDE },
                    onOpenDuplicates = { route = CaptureRoute.DUPLICATES },
                )
                CaptureRoute.CAMERA_CAPTURE -> CameraCaptureScreen(
                    settings = settings,
                    onCaptured = { file, guidance ->
                        pendingFile = file
                        pendingGuidance = guidance
                        route = CaptureRoute.CAPTURE_PREVIEW
                    },
                    onBack = { route = CaptureRoute.HOME },
                )
                CaptureRoute.CAPTURE_PREVIEW -> CapturePreviewScreen(
                    file = pendingFile,
                    guidance = pendingGuidance,
                    onRetake = { route = CaptureRoute.CAMERA_CAPTURE },
                    onSave = { name, kind, notes ->
                        val pid = activeProjectId ?: store.createProject("Quick Captures", "Mixed", "").projectId.also {
                            activeProjectId = it
                        }
                        pendingFile?.let { file ->
                            store.addCaptureFile(
                                projectId = pid,
                                pieceName = name,
                                pieceKind = kind,
                                sourceFile = file,
                                width = pendingGuidance.width,
                                height = pendingGuidance.height,
                                exifOrientation = 1,
                                sharpnessLaplacian = pendingGuidance.sharpnessLaplacian,
                                qualityReady = pendingGuidance.readyToCapture,
                                calibrationBadge = pendingGuidance.calibrationStatus,
                                notes = notes,
                            )
                        }
                        refreshProjects()
                        route = CaptureRoute.PROJECT_DETAIL
                    },
                )
                CaptureRoute.PROJECTS -> ProjectsScreen(
                    projects = projects,
                    onCreateProject = { name, style ->
                        activeProjectId = store.createProject(name, style, "").projectId
                        refreshProjects()
                    },
                    onSelectProject = { pid ->
                        activeProjectId = pid
                        route = CaptureRoute.PROJECT_DETAIL
                    },
                )
                CaptureRoute.PROJECT_DETAIL -> ProjectDetailScreen(
                    project = activeProjectId?.let { store.getProject(it) },
                    onCaptureIntoProject = { route = CaptureRoute.CAMERA_CAPTURE },
                    onInspectCapture = {
                        inspectedItem = it
                        route = CaptureRoute.PIECE_INSPECTOR
                    },
                    onQueueAll = {
                        val proj = activeProjectId?.let { store.getProject(it) } ?: return@ProjectDetailScreen
                        if (pairedDesktop == null) {
                            pendingPairMsg = "Pair with scanCAD Desktop before uploading wirelessly, or export an offline .scancadcap.zip."
                            route = CaptureRoute.PAIRING
                            return@ProjectDetailScreen
                        }
                        proj.captures.forEach { cap ->
                            val alreadyQueued = jobs.any {
                                it.projectId == proj.projectId &&
                                    it.captureId == cap.captureId &&
                                    it.state in listOf(TransferState.QUEUED, TransferState.IN_PROGRESS, TransferState.RETRYING)
                            }
                            if (!alreadyQueued && cap.transferredAtUnix == null) {
                                TransferWorker.enqueue(
                                    context = appContext,
                                    projectId = proj.projectId,
                                    captureId = cap.captureId,
                                    wifiOnly = settings.useWifiOnlyForSync,
                                )
                                jobs.add(
                                    TransferJob(
                                        jobId = "job-${jobs.size + 1}",
                                        projectId = proj.projectId,
                                        captureId = cap.captureId,
                                        pieceName = cap.pieceName,
                                        sha256 = cap.sha256,
                                        state = TransferState.QUEUED,
                                    ),
                                )
                            }
                        }
                        route = CaptureRoute.TRANSFER_QUEUE
                    },
                    onExportPackage = { route = CaptureRoute.PACKAGE_EXPORT },
                )
                CaptureRoute.PIECE_INSPECTOR -> PieceInspectorScreen(
                    item = inspectedItem,
                    onDeleteConfirmed = {
                        val pid = activeProjectId
                        val item = inspectedItem
                        if (pid != null && item != null) {
                            TransferWorker.cancel(appContext, pid, item.captureId)
                            store.deleteCapture(pid, item.captureId, confirmed = true)
                            inspectedItem = null
                            refreshProjects()
                        }
                        route = CaptureRoute.PROJECT_DETAIL
                    },
                    onBack = { route = CaptureRoute.PROJECT_DETAIL },
                )
                CaptureRoute.DUPLICATES -> DuplicatesScreen(store.findDuplicateGroups())
                CaptureRoute.PAIRING -> PairingScreen(
                    onSubmitOffer = { offer ->
                        startPairingPoll(offer, sendInitialRequest = true)
                    },
                    onOpenStatus = { route = CaptureRoute.PAIRING_STATUS },
                )
                CaptureRoute.PAIRING_STATUS -> PairingStatusScreen(
                    pairedDesktop = pairedDesktop,
                    pendingMessage = pendingPairMsg,
                    onForget = {
                        activePairingJob?.cancel()
                        activePairingJob = null
                        pairingManager.forgetPairing()
                        pairedDesktop = null
                        pendingPairMsg = "Desktop unpaired and encrypted credentials wiped from Android Keystore."
                    },
                    onBack = { route = CaptureRoute.HOME },
                )
                CaptureRoute.TRANSFER_QUEUE -> TransferQueueScreen(
                    jobs = jobs,
                    onRetry = { id ->
                        val idx = jobs.indexOfFirst { it.jobId == id }
                        if (idx >= 0) {
                            val job = jobs[idx]
                            TransferWorker.enqueue(
                                context = appContext,
                                projectId = job.projectId,
                                captureId = job.captureId,
                                wifiOnly = settings.useWifiOnlyForSync,
                                forceResend = true,
                            )
                            jobs[idx] = job.copy(
                                state = TransferState.QUEUED,
                                attempts = job.attempts + 1,
                                message = "Re-queued via WorkManager",
                            )
                        }
                    },
                    onCancel = { id ->
                        val idx = jobs.indexOfFirst { it.jobId == id }
                        if (idx >= 0) {
                            val job = jobs[idx]
                            TransferWorker.cancel(appContext, job.projectId, job.captureId)
                            jobs[idx] = job.copy(state = TransferState.CANCELLED)
                        }
                    },
                    onOpenHistory = { route = CaptureRoute.TRANSFER_HISTORY },
                )
                CaptureRoute.TRANSFER_HISTORY -> TransferHistoryScreen(jobs)
                CaptureRoute.PACKAGE_EXPORT -> PackageExportScreen(
                    projects = projects,
                    lastExportMessage = lastExportMsg,
                    onExportProject = { pid ->
                        val out = File(appContext.filesDir, "exports/$pid.scancadcap.zip")
                        store.exportProjectPackage(pid, Build.MODEL ?: "Android", out)
                        lastExportMsg = "Exported verified package: ${out.name} (${out.length() / 1024L} KB)"
                    },
                )
                CaptureRoute.CALIBRATION_GUIDE -> CalibrationGuideScreen()
                CaptureRoute.SETTINGS -> SettingsScreen(
                    settings = settings,
                    onOpenDiagnostics = { route = CaptureRoute.DIAGNOSTICS },
                    onOpenAbout = { route = CaptureRoute.ABOUT },
                ) { settings = it }
                CaptureRoute.DIAGNOSTICS -> DiagnosticsScreen(projects.size, totalCaptures)
                CaptureRoute.ABOUT -> AboutScreen()
            }
        }
    }
}

private fun formatConnectivityError(prefix: String, err: Throwable): String = when (err) {
    is CertificateException, is SSLException ->
        "$prefix: TLS certificate pin mismatch or handshake failed. Verify desktop fingerprint and retry."
    is TransferHttpException -> "$prefix (HTTP ${err.statusCode}): ${err.message}"
    else -> "$prefix: ${err.message ?: err.javaClass.simpleName}"
}
