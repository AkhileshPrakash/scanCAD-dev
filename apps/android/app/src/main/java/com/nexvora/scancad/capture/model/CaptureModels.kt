package com.nexvora.scancad.capture.model

enum class PatternPieceKind(val wireName: String, val label: String) {
    FRONT_BODICE("FrontBodice", "Front Bodice"),
    BACK_BODICE("BackBodice", "Back Bodice"),
    SLEEVE("Sleeve", "Sleeve"),
    COLLAR("Collar", "Collar"),
    POCKET("Pocket", "Pocket"),
    TROUSER_FRONT("TrouserFront", "Trouser Front"),
    TROUSER_BACK("TrouserBack", "Trouser Back"),
    FACING("Facing", "Facing"),
    WAISTBAND("Waistband", "Waistband"),
    OTHER("Other", "Other"),
}

enum class CalibrationBadge(val wireName: String, val shortLabel: String) {
    MARKERS_DETECTED("MARKERS_DETECTED", "Markers Detected"),
    INCOMPLETE_MARKERS("UNCALIBRATED_INCOMPLETE_MARKERS", "Incomplete Markers"),
    UNCALIBRATED("UNCALIBRATED", "UNCALIBRATED"),
}

enum class TransferState {
    QUEUED,
    IN_PROGRESS,
    RETRYING,
    COMPLETED,
    FAILED,
    CANCELLED,
}

data class GuidanceIssue(
    val code: String,
    val severity: String,
    val headline: String,
    val instruction: String,
    val metric: String,
)

data class CaptureGuidance(
    val width: Int = 0,
    val height: Int = 0,
    val sharpnessLaplacian: Double = 0.0,
    val meanLuma: Double = 0.0,
    val unevenSpread: Double = 0.0,
    val detectedArucoMarkers: Int = 0,
    val detectedCharucoCorners: Int = 0,
    val calibrationStatus: CalibrationBadge = CalibrationBadge.UNCALIBRATED,
    val borderClipped: Boolean = false,
    val readyToCapture: Boolean = false,
    val recommendRetake: Boolean = false,
    val issues: List<GuidanceIssue> = emptyList(),
)

data class CaptureItem(
    val captureId: String,
    val pieceName: String,
    val pieceKind: PatternPieceKind,
    val relativeImagePath: String,
    val sha256: String,
    val byteLen: Long,
    val width: Int,
    val height: Int,
    val exifOrientation: Int,
    val sharpnessLaplacian: Double,
    val qualityReady: Boolean,
    val calibrationBadge: CalibrationBadge,
    val capturedAtUnix: Long,
    val notes: String = "",
    val transferredAtUnix: Long? = null,
)

data class CaptureProject(
    val projectId: String,
    val name: String,
    val garmentStyle: String,
    val notes: String,
    val createdAtUnix: Long,
    val updatedAtUnix: Long,
    val captures: List<CaptureItem> = emptyList(),
)

data class PairedDesktop(
    val desktopId: String,
    val desktopName: String,
    val host: String,
    val port: Int,
    val deviceId: String,
    val sharedSecretHex: String,
    val tlsFingerprintSha256: String,
    val pairedAtUnix: Long,
)

data class PairingOffer(
    val protocolVersion: String,
    val desktopId: String,
    val desktopName: String,
    val host: String,
    val port: Int,
    val pairingCode: String,
    val tlsFingerprintSha256: String,
    val expiresAtUnix: Long,
)

data class TransferJob(
    val jobId: String,
    val projectId: String,
    val captureId: String,
    val pieceName: String,
    val sha256: String,
    val state: TransferState,
    val attempts: Int = 0,
    val message: String = "",
    val timestampUnix: Long = System.currentTimeMillis() / 1000L,
)

data class CaptureSettings(
    val preferLandscapeGuide: Boolean = true,
    val requireCalibrationMarkers: Boolean = false,
    val gridOverlayEnabled: Boolean = true,
    val hapticShutterEnabled: Boolean = true,
    val useWifiOnlyForSync: Boolean = true,
    val keepOriginalsUntouched: Boolean = true,
)

object ProtocolConstants {
    const val PROTOCOL_VERSION = "scancad-transfer/v1"
    const val PACKAGE_EXTENSION = "scancadcap.zip"
    const val MAX_IMAGE_BYTES = 64L * 1024L * 1024L
    val BACKOFF_DELAYS_MS = longArrayOf(500L, 1_500L, 4_000L, 10_000L, 30_000L)
}
