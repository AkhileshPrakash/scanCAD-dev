package com.nexvora.scancad.capture.network

import android.content.Context
import androidx.work.BackoffPolicy
import androidx.work.Constraints
import androidx.work.CoroutineWorker
import androidx.work.Data
import androidx.work.ExistingWorkPolicy
import androidx.work.NetworkType
import androidx.work.OneTimeWorkRequestBuilder
import androidx.work.WorkManager
import androidx.work.WorkerParameters
import androidx.work.workDataOf
import com.nexvora.scancad.capture.model.ProtocolConstants
import com.nexvora.scancad.capture.storage.OfflineProjectStore
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.io.File
import java.io.IOException
import java.security.cert.CertificateException
import java.util.concurrent.TimeUnit
import javax.net.ssl.SSLException

/** Classification of upload failures for deterministic retry vs permanent stop behavior. */
enum class TransferFailureKind {
    PERMANENT,
    RETRYABLE,
}

/**
 * WorkManager background uploader honoring Keystore-backed credentials, Wi-Fi-only preference,
 * bounded exponential backoff, duplicate suppression, pre-upload SHA-256 integrity checks,
 * and clean cancellation. Never deletes original photos on device.
 */
class TransferWorker(
    appContext: Context,
    params: WorkerParameters,
) : CoroutineWorker(appContext, params) {
    override suspend fun doWork(): Result = withContext(Dispatchers.IO) {
        if (isStopped) return@withContext Result.retry()

        val projectId = inputData.getString(KEY_PROJECT_ID)
            ?: return@withContext failWith("Missing project_id")
        val captureId = inputData.getString(KEY_CAPTURE_ID)
        val packagePath = inputData.getString(KEY_PACKAGE_PATH)
        val forceResend = inputData.getBoolean(KEY_FORCE_RESEND, false)

        if (runAttemptCount >= ProtocolConstants.BACKOFF_DELAYS_MS.size) {
            return@withContext failWith("Exceeded maximum retry attempts (${ProtocolConstants.BACKOFF_DELAYS_MS.size})")
        }

        val pairingManager = PairingManager.create(applicationContext)
        val desktop = pairingManager.pairedDesktop
            ?: return@withContext failWith("No paired desktop credentials in Android Keystore")

        val client = TransferClient()

        // Package upload path (.scancadcap.zip)
        if (packagePath != null) {
            val pkgFile = File(packagePath)
            if (!pkgFile.exists() || pkgFile.length() <= 0L) {
                return@withContext failWith("Package file missing or empty")
            }
            if (isStopped) return@withContext Result.retry()
            val outcome = client.uploadPackage(desktop, pkgFile)
            return@withContext mapOutcome(outcome)
        }

        // Single capture image upload path
        if (captureId == null) return@withContext failWith("Missing capture_id")
        val store = OfflineProjectStore(File(applicationContext.filesDir, "projects"))
        val proj = store.getProject(projectId)
            ?: return@withContext failWith("Unknown project '$projectId'")
        val item = proj.captures.find { it.captureId == captureId }
            ?: return@withContext failWith("Unknown capture '$captureId'")

        // Guard against duplicate background uploads after restart or repeated enqueue.
        if (item.transferredAtUnix != null && !forceResend) {
            return@withContext Result.success(
                workDataOf(KEY_STATUS to "already_transferred"),
            )
        }

        val file = runCatching { store.resolveSafe(item.relativeImagePath) }.getOrNull()
            ?: return@withContext failWith("Unsafe image path rejected")
        if (!file.exists() || file.length() <= 0L) {
            return@withContext failWith("Capture file missing or empty on device")
        }

        // Pre-upload integrity check (streaming 64 KiB chunks) prevents sending corrupted/truncated photographs.
        val actualSha = OfflineProjectStore.sha256File(file)
        if (!actualSha.equals(item.sha256, ignoreCase = true)) {
            return@withContext failWith("Local photograph SHA-256 mismatch (corrupted file)")
        }

        if (isStopped) return@withContext Result.retry()

        val outcome = client.uploadImage(desktop, projectId, item, file)
        if (outcome.isSuccess) {
            store.markTransferred(projectId, captureId, System.currentTimeMillis() / 1000L)
            return@withContext Result.success(
                workDataOf(
                    KEY_STATUS to "completed",
                    KEY_RESPONSE to outcome.getOrDefault(""),
                ),
            )
        }
        mapOutcome(outcome)
    }

    private fun mapOutcome(outcome: kotlin.Result<String>): Result {
        val err = outcome.exceptionOrNull()
            ?: return Result.success(workDataOf(KEY_STATUS to "completed", KEY_RESPONSE to outcome.getOrDefault("")))
        return when (classifyFailure(err)) {
            TransferFailureKind.PERMANENT -> failWith(err.message ?: "Transfer rejected")
            TransferFailureKind.RETRYABLE -> Result.retry()
        }
    }

    private fun failWith(reason: String): Result =
        Result.failure(workDataOf(KEY_ERROR to reason))

    companion object {
        const val KEY_PROJECT_ID = "project_id"
        const val KEY_CAPTURE_ID = "capture_id"
        const val KEY_PACKAGE_PATH = "package_path"
        const val KEY_FORCE_RESEND = "force_resend"
        const val KEY_STATUS = "status"
        const val KEY_RESPONSE = "response"
        const val KEY_ERROR = "error"

        /** Exposed for JVM unit tests verifying transient vs permanent error handling. */
        internal fun classifyFailure(err: Throwable): TransferFailureKind = when (err) {
            is TransferHttpException -> when (err.statusCode) {
                400, 401, 403, 404, 413, 422, 501 -> TransferFailureKind.PERMANENT
                429 -> TransferFailureKind.RETRYABLE
                in 500..599 -> TransferFailureKind.RETRYABLE
                else -> TransferFailureKind.PERMANENT
            }
            is CertificateException, is SSLException, is SecurityException -> TransferFailureKind.PERMANENT
            is IllegalArgumentException, is IllegalStateException -> TransferFailureKind.PERMANENT
            is IOException -> TransferFailureKind.RETRYABLE
            else -> TransferFailureKind.RETRYABLE
        }

        fun uniqueWorkName(projectId: String, captureId: String): String =
            "scancad_tx_${projectId}_${captureId}"

        fun enqueue(
            context: Context,
            projectId: String,
            captureId: String,
            wifiOnly: Boolean,
            forceResend: Boolean = false,
        ) {
            val constraints = Constraints.Builder()
                .setRequiredNetworkType(if (wifiOnly) NetworkType.UNMETERED else NetworkType.CONNECTED)
                .build()
            val req = OneTimeWorkRequestBuilder<TransferWorker>()
                .setConstraints(constraints)
                .setBackoffCriteria(BackoffPolicy.EXPONENTIAL, 10, TimeUnit.SECONDS)
                .setInputData(
                    Data.Builder()
                        .putString(KEY_PROJECT_ID, projectId)
                        .putString(KEY_CAPTURE_ID, captureId)
                        .putBoolean(KEY_FORCE_RESEND, forceResend)
                        .build(),
                )
                .build()
            val policy = if (forceResend) ExistingWorkPolicy.REPLACE else ExistingWorkPolicy.KEEP
            WorkManager.getInstance(context).enqueueUniqueWork(
                uniqueWorkName(projectId, captureId),
                policy,
                req,
            )
        }

        fun enqueuePackage(
            context: Context,
            projectId: String,
            packageFile: File,
            wifiOnly: Boolean,
        ) {
            val constraints = Constraints.Builder()
                .setRequiredNetworkType(if (wifiOnly) NetworkType.UNMETERED else NetworkType.CONNECTED)
                .build()
            val req = OneTimeWorkRequestBuilder<TransferWorker>()
                .setConstraints(constraints)
                .setBackoffCriteria(BackoffPolicy.EXPONENTIAL, 10, TimeUnit.SECONDS)
                .setInputData(
                    Data.Builder()
                        .putString(KEY_PROJECT_ID, projectId)
                        .putString(KEY_PACKAGE_PATH, packageFile.absolutePath)
                        .build(),
                )
                .build()
            WorkManager.getInstance(context).enqueueUniqueWork(
                "scancad_pkg_${projectId}_${packageFile.name}",
                ExistingWorkPolicy.KEEP,
                req,
            )
        }

        fun cancel(context: Context, projectId: String, captureId: String) {
            WorkManager.getInstance(context)
                .cancelUniqueWork(uniqueWorkName(projectId, captureId))
        }
    }
}
