package com.nexvora.scancad.capture.camera

import android.content.Context
import androidx.camera.core.Camera
import androidx.camera.core.CameraSelector
import androidx.camera.core.FocusMeteringAction
import androidx.camera.core.ImageAnalysis
import androidx.camera.core.ImageCapture
import androidx.camera.core.ImageCaptureException
import androidx.camera.core.ImageProxy
import androidx.camera.core.Preview
import androidx.camera.core.SurfaceOrientedMeteringPointFactory
import androidx.camera.lifecycle.ProcessCameraProvider
import androidx.camera.view.PreviewView
import androidx.core.content.ContextCompat
import androidx.lifecycle.LifecycleOwner
import com.nexvora.scancad.capture.model.CaptureGuidance
import com.nexvora.scancad.capture.rust.ScanCadNative
import java.io.File
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicLong

/**
 * CameraX controller optimized for modest Android hardware (e.g. Samsung Galaxy M20):
 * - Preview runs smoothly via Hardware Surface.
 * - ImageAnalysis downsamples luma (Y plane) on a single background executor with ~350 ms throttle.
 * - ImageCapture writes untouched full-resolution JPEG bytes directly to scoped storage.
 */
class CameraXController(private val context: Context) {
    private val analysisExecutor = Executors.newSingleThreadExecutor()
    private val lastAnalysisMs = AtomicLong(0L)
    private var prevGray: ByteArray? = null
    private var camera: Camera? = null
    private var imageCapture: ImageCapture? = null
    private var torchEnabled = false

    fun bind(
        lifecycleOwner: LifecycleOwner,
        previewView: PreviewView,
        onGuidance: (CaptureGuidance) -> Unit,
        onError: (String) -> Unit,
    ) {
        val providerFuture = ProcessCameraProvider.getInstance(context)
        providerFuture.addListener({
            try {
                val provider = providerFuture.get()
                val preview = Preview.Builder().build().also {
                    it.setSurfaceProvider(previewView.surfaceProvider)
                }
                val capture = ImageCapture.Builder()
                    .setCaptureMode(ImageCapture.CAPTURE_MODE_MAXIMIZE_QUALITY)
                    .setJpegQuality(95)
                    .build()
                val analysis = ImageAnalysis.Builder()
                    .setBackpressureStrategy(ImageAnalysis.STRATEGY_KEEP_ONLY_LATEST)
                    .build()
                    .also { analyzer ->
                        analyzer.setAnalyzer(analysisExecutor) { proxy ->
                            processAnalysisFrame(proxy, onGuidance)
                        }
                    }

                provider.unbindAll()
                camera = provider.bindToLifecycle(
                    lifecycleOwner,
                    CameraSelector.DEFAULT_BACK_CAMERA,
                    preview,
                    capture,
                    analysis,
                )
                imageCapture = capture
            } catch (t: Throwable) {
                onError(t.message ?: "Failed to initialize CameraX")
            }
        }, ContextCompat.getMainExecutor(context))
    }

    private fun processAnalysisFrame(
        proxy: ImageProxy,
        onGuidance: (CaptureGuidance) -> Unit,
    ) {
        try {
            val now = System.currentTimeMillis()
            if (now - lastAnalysisMs.get() < 350L) {
                return
            }
            lastAnalysisMs.set(now)
            val yPlane = proxy.planes.firstOrNull() ?: return
            val srcW = proxy.width
            val srcH = proxy.height
            val step = maxOf(1, maxOf(srcW, srcH) / 480)
            val dstW = (srcW / step).coerceAtLeast(8)
            val dstH = (srcH / step).coerceAtLeast(8)
            val rowStride = yPlane.rowStride
            val pixelStride = yPlane.pixelStride
            val buf = yPlane.buffer
            val out = ByteArray(dstW * dstH)
            for (y in 0 until dstH) {
                val sy = (y * step).coerceAtMost(srcH - 1)
                for (x in 0 until dstW) {
                    val sx = (x * step).coerceAtMost(srcW - 1)
                    val idx = sy * rowStride + sx * pixelStride
                    if (idx in 0 until buf.limit()) {
                        out[y * dstW + x] = buf.get(idx)
                    }
                }
            }
            val report = ScanCadNative.analyzeFrame(out, dstW, dstH, prevGray)
            prevGray = out
            onGuidance(report)
        } finally {
            proxy.close()
        }
    }

    fun captureFullResolution(
        outputFile: File,
        onSaved: (File) -> Unit,
        onError: (String) -> Unit,
    ) {
        val capture = imageCapture ?: run {
            onError("Camera not ready yet")
            return
        }
        val opts = ImageCapture.OutputFileOptions.Builder(outputFile).build()
        capture.takePicture(
            opts,
            ContextCompat.getMainExecutor(context),
            object : ImageCapture.OnImageSavedCallback {
                override fun onImageSaved(outputFileResults: ImageCapture.OutputFileResults) {
                    onSaved(outputFile)
                }

                override fun onError(exception: ImageCaptureException) {
                    onError(exception.message ?: "Capture failed")
                }
            },
        )
    }

    fun toggleTorch(): Boolean {
        val cam = camera ?: return false
        if (!cam.cameraInfo.hasFlashUnit()) return false
        torchEnabled = !torchEnabled
        cam.cameraControl.enableTorch(torchEnabled)
        return torchEnabled
    }

    fun setExposureCompensation(index: Int) {
        val cam = camera ?: return
        val range = cam.cameraInfo.exposureState.exposureCompensationRange
        cam.cameraControl.setExposureCompensationIndex(index.coerceIn(range.lower, range.upper))
    }

    fun tapToFocus(xNorm: Float, yNorm: Float) {
        val cam = camera ?: return
        val factory = SurfaceOrientedMeteringPointFactory(1f, 1f)
        val point = factory.createPoint(xNorm.coerceIn(0f, 1f), yNorm.coerceIn(0f, 1f))
        cam.cameraControl.startFocusAndMetering(FocusMeteringAction.Builder(point).build())
    }

    fun shutdown() {
        analysisExecutor.shutdown()
    }
}
