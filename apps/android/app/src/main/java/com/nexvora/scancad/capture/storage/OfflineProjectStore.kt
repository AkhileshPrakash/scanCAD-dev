package com.nexvora.scancad.capture.storage

import com.nexvora.scancad.capture.model.CalibrationBadge
import com.nexvora.scancad.capture.model.CaptureItem
import com.nexvora.scancad.capture.model.CaptureProject
import com.nexvora.scancad.capture.model.PatternPieceKind
import com.nexvora.scancad.capture.model.ProtocolConstants
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.io.FileOutputStream
import java.nio.charset.StandardCharsets
import java.security.MessageDigest
import java.util.zip.CRC32
import java.util.zip.ZipEntry
import java.util.zip.ZipOutputStream

/**
 * Offline scoped-storage repository mirroring `scancad-mobile-core`'s atomic index,
 * backup recovery, SHA-256 provenance, confirm-gated delete, and `.scancadcap.zip`
 * STORE-mode package format (byte-compatible with scanCAD Desktop).
 */
class OfflineProjectStore(private val rootDir: File) {
    private val indexFile = File(rootDir, "store_index.json")
    private val backupFile = File(rootDir, "store_index.backup.json")
    private var nextSeq: Long = 1L
    private val projects = linkedMapOf<String, CaptureProject>()

    init {
        rootDir.mkdirs()
        loadWithRecovery()
    }

    @Synchronized
    fun listProjects(query: String = ""): List<CaptureProject> {
        val q = query.trim().lowercase()
        return projects.values
            .filter {
                q.isEmpty() ||
                    it.name.lowercase().contains(q) ||
                    it.garmentStyle.lowercase().contains(q) ||
                    it.notes.lowercase().contains(q)
            }
            .sortedByDescending { it.updatedAtUnix }
    }

    @Synchronized
    fun getProject(projectId: String): CaptureProject? = projects[projectId]

    @Synchronized
    fun createProject(name: String, garmentStyle: String, notes: String): CaptureProject {
        val trimmed = name.trim()
        require(trimmed.isNotEmpty()) { "Project name must not be empty" }
        val now = System.currentTimeMillis() / 1000L
        val id = "proj-${nextSeq++.toString().padStart(4, '0')}"
        val proj = CaptureProject(
            projectId = id,
            name = trimmed,
            garmentStyle = garmentStyle.trim(),
            notes = notes.trim(),
            createdAtUnix = now,
            updatedAtUnix = now,
        )
        File(rootDir, id).mkdirs()
        projects[id] = proj
        saveAtomic()
        return proj
    }

    fun addCaptureFile(
        projectId: String,
        pieceName: String,
        pieceKind: PatternPieceKind,
        sourceFile: File,
        width: Int,
        height: Int,
        exifOrientation: Int,
        sharpnessLaplacian: Double,
        qualityReady: Boolean,
        calibrationBadge: CalibrationBadge,
        notes: String = "",
    ): CaptureItem {
        val proj = projects[projectId] ?: error("Unknown project '$projectId'")
        require(sourceFile.exists() && sourceFile.length() <= ProtocolConstants.MAX_IMAGE_BYTES) {
            "Image missing or exceeds 64 MiB safety cap"
        }
        val bytes = sourceFile.readBytes()
        val sha = sha256Hex(bytes)
        val safeName = sanitizeFilename(sourceFile.name)
        val cid = "cap-${nextSeq++.toString().padStart(5, '0')}"
        val rel = "$projectId/${cid}_$safeName"
        val dest = File(rootDir, rel)
        dest.parentFile?.mkdirs()
        writeAtomic(dest, bytes)
        val now = System.currentTimeMillis() / 1000L
        val item = CaptureItem(
            captureId = cid,
            pieceName = pieceName.trim().ifEmpty { pieceKind.label },
            pieceKind = pieceKind,
            relativeImagePath = rel,
            sha256 = sha,
            byteLen = bytes.size.toLong(),
            width = width,
            height = height,
            exifOrientation = exifOrientation.coerceIn(1, 8),
            sharpnessLaplacian = sharpnessLaplacian,
            qualityReady = qualityReady,
            calibrationBadge = calibrationBadge,
            capturedAtUnix = now,
            notes = notes.trim(),
        )
        projects[projectId] = proj.copy(
            updatedAtUnix = now,
            captures = proj.captures + item,
        )
        saveAtomic()
        return item
    }

    fun renameCapture(
        projectId: String,
        captureId: String,
        newName: String,
        newKind: PatternPieceKind,
    ) {
        val proj = projects[projectId] ?: error("Unknown project '$projectId'")
        val now = System.currentTimeMillis() / 1000L
        projects[projectId] = proj.copy(
            updatedAtUnix = now,
            captures = proj.captures.map {
                if (it.captureId == captureId) it.copy(pieceName = newName.trim(), pieceKind = newKind) else it
            },
        )
        saveAtomic()
    }

    @Synchronized
    fun reload() {
        loadWithRecovery()
    }

    @Synchronized
    fun markTransferred(
        projectId: String,
        captureId: String,
        transferredAtUnix: Long = System.currentTimeMillis() / 1000L,
    ) {
        val proj = projects[projectId] ?: error("Unknown project '$projectId'")
        projects[projectId] = proj.copy(
            updatedAtUnix = transferredAtUnix,
            captures = proj.captures.map {
                if (it.captureId == captureId) it.copy(transferredAtUnix = transferredAtUnix) else it
            },
        )
        saveAtomic()
    }

    @Synchronized
    fun deleteCapture(projectId: String, captureId: String, confirmed: Boolean) {
        require(confirmed) { "Explicit confirmation required before deleting a capture" }
        val proj = projects[projectId] ?: error("Unknown project '$projectId'")
        val removed = proj.captures.find { it.captureId == captureId } ?: return
        resolveSafe(removed.relativeImagePath).delete()
        projects[projectId] = proj.copy(
            updatedAtUnix = System.currentTimeMillis() / 1000L,
            captures = proj.captures.filterNot { it.captureId == captureId },
        )
        saveAtomic()
    }

    @Synchronized
    fun findDuplicateGroups(): Map<String, List<Pair<String, CaptureItem>>> {
        val map = linkedMapOf<String, MutableList<Pair<String, CaptureItem>>>()
        for (proj in projects.values) {
            for (cap in proj.captures) {
                map.getOrPut(cap.sha256) { mutableListOf() }.add(proj.projectId to cap)
            }
        }
        return map.filterValues { it.size > 1 }
    }

    fun resolveSafe(relativePath: String): File {
        require(
            relativePath.isNotBlank() &&
                !relativePath.contains("..") &&
                !relativePath.startsWith("/") &&
                !relativePath.contains("\\") &&
                !relativePath.contains(':') &&
                !relativePath.contains('\u0000')
        ) {
            "Unsafe relative path rejected: $relativePath"
        }
        val base = rootDir.canonicalPath
        val resolved = File(rootDir, relativePath).canonicalFile
        require(resolved.path.startsWith(base + File.separator)) {
            "Path escapes project storage root: $relativePath"
        }
        return resolved
    }

    /**
     * Exports a STORE-mode `.scancadcap.zip` package matching desktop `scancad-transfer-protocol`
     * with `manifest.json` + SHA-256 checksums for every image entry.
     */
    @Synchronized
    fun exportProjectPackage(projectId: String, sourceDevice: String, outZip: File): File {
        val proj = projects[projectId] ?: error("Unknown project '$projectId'")
        outZip.parentFile?.mkdirs()
        val maxPackageBytes = 256L * 1024L * 1024L
        var totalBytes = 0L
        val filesJson = JSONArray()
        val entries = mutableListOf<Pair<String, ByteArray>>()
        for (cap in proj.captures) {
            val file = resolveSafe(cap.relativeImagePath)
            val fileLen = file.length()
            totalBytes += fileLen
            require(totalBytes <= maxPackageBytes) {
                "Package exceeds 256 MiB transfer safety cap"
            }
            val bytes = file.readBytes()
            val entryName = "images/${file.name}"
            val sha = sha256Hex(bytes)
            filesJson.put(
                JSONObject()
                    .put("relative_path", entryName)
                    .put("piece_name", cap.pieceName)
                    .put("piece_kind", cap.pieceKind.wireName)
                    .put("calibration_status", cap.calibrationBadge.wireName)
                    .put("sha256", sha)
                    .put("byte_len", bytes.size.toLong())
                    .put("exif_orientation", cap.exifOrientation)
            )
            entries.add(entryName to bytes)
        }
        val manifest = JSONObject()
            .put("protocol_version", ProtocolConstants.PROTOCOL_VERSION)
            .put("project_id", proj.projectId)
            .put("project_name", proj.name)
            .put("source_device", sourceDevice)
            .put("created_at_unix", System.currentTimeMillis() / 1000L)
            .put("notes", proj.notes)
            .put("files", filesJson)
            .toString()
            .toByteArray(StandardCharsets.UTF_8)

        val tmp = File(outZip.parentFile, "${outZip.name}.scancad_tmp")
        ZipOutputStream(FileOutputStream(tmp)).use { zos ->
            writeStoredEntry(zos, "manifest.json", manifest)
            for ((name, data) in entries) {
                writeStoredEntry(zos, name, data)
            }
        }
        if (!tmp.renameTo(outZip)) {
            val backup = if (outZip.exists()) File(outZip.parentFile, "${outZip.name}.prev_bak") else null
            if (backup != null) {
                if (backup.exists()) backup.delete()
                check(outZip.renameTo(backup)) { "Could not preserve previous export for ${outZip.name}" }
            }
            if (!tmp.renameTo(outZip)) {
                backup?.renameTo(outZip)
                tmp.delete()
                error("Atomic rename failed for ${outZip.name}")
            }
            backup?.delete()
        }
        return outZip
    }

    private fun writeStoredEntry(zos: ZipOutputStream, name: String, data: ByteArray) {
        val crc = CRC32().apply { update(data) }
        val entry = ZipEntry(name).apply {
            method = ZipEntry.STORED
            size = data.size.toLong()
            compressedSize = data.size.toLong()
            this.crc = crc.value
        }
        zos.putNextEntry(entry)
        zos.write(data)
        zos.closeEntry()
    }

    private fun saveAtomic() {
        val arr = JSONArray()
        for (p in projects.values) {
            val caps = JSONArray()
            for (c in p.captures) {
                caps.put(
                    JSONObject()
                        .put("capture_id", c.captureId)
                        .put("piece_name", c.pieceName)
                        .put("piece_kind", c.pieceKind.wireName)
                        .put("relative_image_path", c.relativeImagePath)
                        .put("sha256", c.sha256)
                        .put("byte_len", c.byteLen)
                        .put("width", c.width)
                        .put("height", c.height)
                        .put("exif_orientation", c.exifOrientation)
                        .put("sharpness_laplacian", c.sharpnessLaplacian)
                        .put("quality_ready", c.qualityReady)
                        .put("calibration_badge", c.calibrationBadge.wireName)
                        .put("captured_at_unix", c.capturedAtUnix)
                        .put("notes", c.notes)
                        .put("transferred_at_unix", c.transferredAtUnix ?: JSONObject.NULL)
                )
            }
            arr.put(
                JSONObject()
                    .put("project_id", p.projectId)
                    .put("name", p.name)
                    .put("garment_style", p.garmentStyle)
                    .put("notes", p.notes)
                    .put("created_at_unix", p.createdAtUnix)
                    .put("updated_at_unix", p.updatedAtUnix)
                    .put("captures", caps)
            )
        }
        val payload = JSONObject()
            .put("schema_version", 1)
            .put("next_seq", nextSeq)
            .put("projects", arr)
            .toString()
            .toByteArray(StandardCharsets.UTF_8)
        if (indexFile.exists()) {
            writeAtomic(backupFile, indexFile.readBytes())
        }
        writeAtomic(indexFile, payload)
    }

    private fun loadWithRecovery() {
        val candidate = when {
            indexFile.exists() -> indexFile
            backupFile.exists() -> backupFile
            else -> return
        }
        runCatching { parseIndex(candidate.readText(StandardCharsets.UTF_8)) }
            .onFailure {
                if (candidate == indexFile && backupFile.exists()) {
                    parseIndex(backupFile.readText(StandardCharsets.UTF_8))
                }
            }
    }

    private fun parseIndex(raw: String) {
        val root = JSONObject(raw)
        nextSeq = root.optLong("next_seq", 1L).coerceAtLeast(1L)
        projects.clear()
        val arr = root.optJSONArray("projects") ?: return
        for (i in 0 until arr.length()) {
            val po = arr.getJSONObject(i)
            val id = po.getString("project_id")
            val capsArr = po.optJSONArray("captures") ?: JSONArray()
            val caps = buildList {
                for (j in 0 until capsArr.length()) {
                    val co = capsArr.getJSONObject(j)
                    val rel = co.getString("relative_image_path")
                    if (rel.contains("..") || rel.startsWith("/") || rel.contains("\\")) continue
                    val kind = PatternPieceKind.entries.find {
                        it.wireName == co.optString("piece_kind")
                    } ?: PatternPieceKind.OTHER
                    val badge = CalibrationBadge.entries.find {
                        it.wireName == co.optString("calibration_badge")
                    } ?: CalibrationBadge.UNCALIBRATED
                    add(
                        CaptureItem(
                            captureId = co.getString("capture_id"),
                            pieceName = co.optString("piece_name"),
                            pieceKind = kind,
                            relativeImagePath = rel,
                            sha256 = co.optString("sha256"),
                            byteLen = co.optLong("byte_len"),
                            width = co.optInt("width"),
                            height = co.optInt("height"),
                            exifOrientation = co.optInt("exif_orientation", 1),
                            sharpnessLaplacian = co.optDouble("sharpness_laplacian", 0.0),
                            qualityReady = co.optBoolean("quality_ready", false),
                            calibrationBadge = badge,
                            capturedAtUnix = co.optLong("captured_at_unix"),
                            notes = co.optString("notes"),
                            transferredAtUnix = if (co.isNull("transferred_at_unix")) null else co.optLong("transferred_at_unix"),
                        )
                    )
                }
            }
            projects[id] = CaptureProject(
                projectId = id,
                name = po.optString("name", id),
                garmentStyle = po.optString("garment_style"),
                notes = po.optString("notes"),
                createdAtUnix = po.optLong("created_at_unix"),
                updatedAtUnix = po.optLong("updated_at_unix"),
                captures = caps,
            )
        }
    }

    private fun writeAtomic(target: File, bytes: ByteArray) {
        val tmp = File(target.parentFile, "${target.name}.${System.nanoTime()}.scancad_tmp")
        FileOutputStream(tmp).use {
            it.write(bytes)
            it.fd.sync()
        }
        if (!tmp.renameTo(target)) {
            if (target.exists()) target.delete()
            check(tmp.renameTo(target)) { "Atomic file replace failed for ${target.name}" }
        }
    }

    companion object {
        fun sanitizeFilename(raw: String): String {
            require(
                raw.isNotBlank() &&
                    !raw.contains("..") &&
                    !raw.contains('/') &&
                    !raw.contains('\\') &&
                    !raw.contains(':') &&
                    !raw.contains('\u0000')
            ) {
                "Unsafe filename rejected: $raw"
            }
            val cleaned = raw.replace(Regex("[^A-Za-z0-9._ -]"), "_").trim().trim('.')
            require(cleaned.isNotEmpty() && cleaned.length <= 140) {
                "Invalid sanitized filename length: $raw"
            }
            return cleaned
        }

        fun sha256Hex(data: ByteArray): String {
            val digest = MessageDigest.getInstance("SHA-256").digest(data)
            return digest.joinToString("") { "%02x".format(it) }
        }

        /** Streaming SHA-256 helper avoiding full-file JVM heap allocation on low-RAM Android devices. */
        fun sha256File(file: File): String {
            val md = MessageDigest.getInstance("SHA-256")
            val buf = ByteArray(64 * 1024)
            file.inputStream().use { input ->
                while (true) {
                    val read = input.read(buf)
                    if (read <= 0) break
                    md.update(buf, 0, read)
                }
            }
            return md.digest().joinToString("") { "%02x".format(it) }
        }
    }
}
