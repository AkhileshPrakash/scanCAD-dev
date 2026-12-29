/*
 * Isolated Win32 Media Foundation UVC camera adapter for scanCAD by Nexvora.
 * License: Apache-2.0
 *
 * Uses pure C11 COBJMACROS against standard Windows 10/11 system DLLs:
 *   ole32.dll, MFPlat.DLL, MF.dll, MFReadWrite.dll
 * No kernel drivers, no third-party SDKs, no cloud endpoints.
 */

#include <windows.h>
#include <mfapi.h>
#include <mfidl.h>
#include <mfreadwrite.h>
#include <mferror.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

static int mf_get_u32_pair(IMFMediaType *mt, const GUID *key, UINT32 *hi, UINT32 *lo) {
    UINT64 packed = 0;
    HRESULT hr = IMFMediaType_GetUINT64(mt, key, &packed);
    if (FAILED(hr)) {
        return -1;
    }
    *hi = (UINT32)(packed >> 32);
    *lo = (UINT32)(packed & 0xFFFFFFFFu);
    return 0;
}

static size_t append_json_escaped(char *dst, size_t cap, size_t pos, const char *src) {
    while (*src && pos + 6 < cap) {
        unsigned char c = (unsigned char)*src++;
        if (c == '"' || c == '\\') {
            dst[pos++] = '\\';
            dst[pos++] = (char)c;
        } else if (c < 0x20) {
            int n = snprintf(dst + pos, cap - pos, "\\u%04x", (unsigned)c);
            if (n > 0) {
                pos += (size_t)n;
            }
        } else {
            dst[pos++] = (char)c;
        }
    }
    return pos;
}

static void wide_to_utf8(const WCHAR *w, char *out, size_t cap) {
    if (!w || cap == 0) {
        if (cap > 0) {
            out[0] = '\0';
        }
        return;
    }
    int n = WideCharToMultiByte(CP_UTF8, 0, w, -1, out, (int)cap, NULL, NULL);
    if (n <= 0) {
        out[0] = '\0';
    }
}

static void copy_err(char *buf, size_t cap, const char *msg, HRESULT hr) {
    if (!buf || cap == 0) {
        return;
    }
    if (hr != S_OK) {
        snprintf(buf, cap, "%s (HRESULT=0x%08lX)", msg, (unsigned long)hr);
    } else {
        snprintf(buf, cap, "%s", msg);
    }
}

/*
 * Enumerates video capture devices via Media Foundation and writes a compact
 * JSON array into `out_json`: [{"index":0,"name":"...","symbolic_link":"..."}]
 * Returns device count (>= 0) on success, or negative error code on failure.
 */
int scancad_mf_list_cameras(char *out_json, size_t out_cap) {
    if (!out_json || out_cap < 4) {
        return -1;
    }
    out_json[0] = '[';
    out_json[1] = ']';
    out_json[2] = '\0';

    HRESULT hr_com = CoInitializeEx(NULL, COINIT_MULTITHREADED);
    int com_uninit = SUCCEEDED(hr_com);

    HRESULT hr = MFStartup(MF_VERSION, MFSTARTUP_LITE);
    if (FAILED(hr)) {
        if (com_uninit) {
            CoUninitialize();
        }
        return -2;
    }

    IMFAttributes *attrs = NULL;
    IMFActivate **devices = NULL;
    UINT32 count = 0;
    int result = 0;

    hr = MFCreateAttributes(&attrs, 1);
    if (FAILED(hr)) {
        result = -3;
        goto cleanup;
    }
    hr = IMFAttributes_SetGUID(
        attrs,
        &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE,
        &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID
    );
    if (FAILED(hr)) {
        result = -4;
        goto cleanup;
    }

    hr = MFEnumDeviceSources(attrs, &devices, &count);
    if (FAILED(hr)) {
        result = (hr == E_ACCESSDENIED) ? -10 : -5;
        goto cleanup;
    }

    size_t pos = 0;
    out_json[pos++] = '[';
    for (UINT32 i = 0; i < count && pos + 32 < out_cap; ++i) {
        WCHAR *w_name = NULL;
        WCHAR *w_link = NULL;
        UINT32 len = 0;
        char name_utf8[256] = "UVC Camera";
        char link_utf8[512] = "";

        if (SUCCEEDED(IMFActivate_GetAllocatedString(
                devices[i], &MF_DEVSOURCE_ATTRIBUTE_FRIENDLY_NAME, &w_name, &len))) {
            wide_to_utf8(w_name, name_utf8, sizeof(name_utf8));
            CoTaskMemFree(w_name);
        }
        if (SUCCEEDED(IMFActivate_GetAllocatedString(
                devices[i],
                &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_SYMBOLIC_LINK,
                &w_link,
                &len))) {
            wide_to_utf8(w_link, link_utf8, sizeof(link_utf8));
            CoTaskMemFree(w_link);
        }

        if (i > 0 && pos + 2 < out_cap) {
            out_json[pos++] = ',';
        }
        int hdr = snprintf(out_json + pos, out_cap - pos, "{\"index\":%u,\"name\":\"", (unsigned)i);
        if (hdr > 0) {
            pos += (size_t)hdr;
        }
        pos = append_json_escaped(out_json, out_cap, pos, name_utf8);
        const char *mid = "\",\"symbolic_link\":\"";
        size_t mid_len = strlen(mid);
        if (pos + mid_len + 4 < out_cap) {
            memcpy(out_json + pos, mid, mid_len);
            pos += mid_len;
        }
        pos = append_json_escaped(out_json, out_cap, pos, link_utf8);
        if (pos + 3 < out_cap) {
            out_json[pos++] = '"';
            out_json[pos++] = '}';
        }
    }
    if (pos + 2 <= out_cap) {
        out_json[pos++] = ']';
        out_json[pos] = '\0';
    } else {
        out_json[out_cap - 1] = '\0';
    }
    result = (int)count;

cleanup:
    if (devices) {
        for (UINT32 i = 0; i < count; ++i) {
            if (devices[i]) {
                IMFActivate_Release(devices[i]);
            }
        }
        CoTaskMemFree(devices);
    }
    if (attrs) {
        IMFAttributes_Release(attrs);
    }
    MFShutdown();
    if (com_uninit) {
        CoUninitialize();
    }
    return result;
}

/*
 * Captures one grayscale (luma Y8) frame from UVC camera `device_index` into `out_gray`,
 * bounded strictly by `out_cap`. Uses NV12 / YUY2 / RGB32 native media-type negotiation
 * and extracts the Y plane (or BT.601 luma) without retaining full RGB history buffers.
 *
 * Returns:
 *   0  success
 *  -1  invalid arguments
 *  -2  MFStartup failed
 *  -3  camera index not found / disconnected
 *  -4  permission denied (camera privacy disabled or in use)
 *  -5  source reader / stream start error
 *  -6  frame exceeds caller buffer bound (`out_cap`)
 *  -7  no video frame arrived (timeout / EOS)
 */
int scancad_mf_capture_gray_frame(
    UINT32 device_index,
    UINT32 preferred_w,
    UINT32 preferred_h,
    uint8_t *out_gray,
    size_t out_cap,
    UINT32 *out_w,
    UINT32 *out_h,
    char *err_buf,
    size_t err_cap
) {
    if (!out_gray || out_cap == 0 || !out_w || !out_h) {
        copy_err(err_buf, err_cap, "Invalid capture output buffer.", S_OK);
        return -1;
    }
    *out_w = 0;
    *out_h = 0;

    HRESULT hr_com = CoInitializeEx(NULL, COINIT_MULTITHREADED);
    int com_uninit = SUCCEEDED(hr_com);

    HRESULT hr = MFStartup(MF_VERSION, MFSTARTUP_LITE);
    if (FAILED(hr)) {
        copy_err(err_buf, err_cap, "MFStartup failed.", hr);
        if (com_uninit) {
            CoUninitialize();
        }
        return -2;
    }

    IMFAttributes *attrs = NULL;
    IMFActivate **devices = NULL;
    UINT32 count = 0;
    IMFMediaSource *source = NULL;
    IMFSourceReader *reader = NULL;
    IMFMediaType *req_type = NULL;
    IMFMediaType *cur_type = NULL;
    IMFSample *sample = NULL;
    IMFMediaBuffer *buffer = NULL;
    int rc = -5;

    hr = MFCreateAttributes(&attrs, 1);
    if (FAILED(hr)) {
        copy_err(err_buf, err_cap, "MFCreateAttributes failed.", hr);
        goto cleanup;
    }
    hr = IMFAttributes_SetGUID(
        attrs,
        &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE,
        &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID
    );
    if (FAILED(hr)) {
        copy_err(err_buf, err_cap, "Failed to configure video capture source attribute.", hr);
        goto cleanup;
    }
    hr = MFEnumDeviceSources(attrs, &devices, &count);
    if (FAILED(hr)) {
        copy_err(err_buf, err_cap, "MFEnumDeviceSources failed.", hr);
        rc = (hr == E_ACCESSDENIED) ? -4 : -3;
        goto cleanup;
    }
    if (device_index >= count) {
        copy_err(err_buf, err_cap, "Requested camera device index is not connected.", S_OK);
        rc = -3;
        goto cleanup;
    }

    hr = IMFActivate_ActivateObject(devices[device_index], &IID_IMFMediaSource, (void **)&source);
    if (FAILED(hr)) {
        copy_err(err_buf, err_cap, "Camera activation failed (check Windows Camera privacy).", hr);
        rc = (hr == E_ACCESSDENIED || hr == MF_E_VIDEO_RECORDING_DEVICE_INVALIDATED) ? -4 : -5;
        goto cleanup;
    }

    hr = MFCreateSourceReaderFromMediaSource(source, NULL, &reader);
    if (FAILED(hr)) {
        copy_err(err_buf, err_cap, "MFCreateSourceReaderFromMediaSource failed.", hr);
        goto cleanup;
    }

    if (SUCCEEDED(MFCreateMediaType(&req_type))) {
        IMFMediaType_SetGUID(req_type, &MF_MT_MAJOR_TYPE, &MFMediaType_Video);
        IMFMediaType_SetGUID(req_type, &MF_MT_SUBTYPE, &MFVideoFormat_NV12);
        if (preferred_w > 0 && preferred_h > 0) {
            UINT64 packed = ((UINT64)preferred_w << 32) | (UINT64)preferred_h;
            IMFMediaType_SetUINT64(req_type, &MF_MT_FRAME_SIZE, packed);
        }
        (void)IMFSourceReader_SetCurrentMediaType(
            reader, (DWORD)MF_SOURCE_READER_FIRST_VIDEO_STREAM, NULL, req_type
        );
    }

    hr = IMFSourceReader_GetCurrentMediaType(
        reader, (DWORD)MF_SOURCE_READER_FIRST_VIDEO_STREAM, &cur_type
    );
    if (FAILED(hr)) {
        copy_err(err_buf, err_cap, "Failed to read active camera media type.", hr);
        goto cleanup;
    }

    UINT32 frame_w = 0, frame_h = 0, fps_num = 0, fps_den = 0;
    if (mf_get_u32_pair(cur_type, &MF_MT_FRAME_SIZE, &frame_w, &frame_h) != 0 ||
        frame_w == 0 || frame_h == 0) {
        copy_err(err_buf, err_cap, "Camera reported invalid frame dimensions.", S_OK);
        goto cleanup;
    }
    (void)mf_get_u32_pair(cur_type, &MF_MT_FRAME_RATE, &fps_num, &fps_den);
    (void)fps_num;
    (void)fps_den;

    size_t needed = (size_t)frame_w * (size_t)frame_h;
    if (needed > out_cap || needed / (size_t)frame_w != (size_t)frame_h) {
        copy_err(err_buf, err_cap, "Camera frame exceeds bounded capture buffer limit.", S_OK);
        rc = -6;
        goto cleanup;
    }

    GUID subtype = {0};
    (void)IMFMediaType_GetGUID(cur_type, &MF_MT_SUBTYPE, &subtype);

    /* Pull up to 8 warm-up ticks to skip initial empty exposure samples. */
    DWORD stream_flags = 0;
    LONGLONG ts = 0;
    for (int attempt = 0; attempt < 8; ++attempt) {
        if (sample) {
            IMFSample_Release(sample);
            sample = NULL;
        }
        hr = IMFSourceReader_ReadSample(
            reader,
            (DWORD)MF_SOURCE_READER_FIRST_VIDEO_STREAM,
            0,
            NULL,
            &stream_flags,
            &ts,
            &sample
        );
        if (FAILED(hr)) {
            copy_err(err_buf, err_cap, "Camera disconnected or ReadSample failed.", hr);
            rc = (hr == MF_E_HW_MFT_FAILED_START_STREAMING || hr == E_ACCESSDENIED) ? -4 : -3;
            goto cleanup;
        }
        if (stream_flags & MF_SOURCE_READERF_ENDOFSTREAM) {
            copy_err(err_buf, err_cap, "Camera stream ended unexpectedly.", S_OK);
            rc = -3;
            goto cleanup;
        }
        if (sample) {
            break;
        }
    }

    if (!sample) {
        copy_err(err_buf, err_cap, "Timed out waiting for a camera frame.", S_OK);
        rc = -7;
        goto cleanup;
    }

    hr = IMFSample_ConvertToContiguousBuffer(sample, &buffer);
    if (FAILED(hr)) {
        copy_err(err_buf, err_cap, "Failed to lock camera sample buffer.", hr);
        goto cleanup;
    }

    BYTE *data = NULL;
    DWORD max_len = 0, cur_len = 0;
    hr = IMFMediaBuffer_Lock(buffer, &data, &max_len, &cur_len);
    if (FAILED(hr) || !data) {
        copy_err(err_buf, err_cap, "IMFMediaBuffer_Lock failed.", hr);
        goto cleanup;
    }

    if (IsEqualGUID(&subtype, &MFVideoFormat_NV12) && cur_len >= needed) {
        memcpy(out_gray, data, needed);
        rc = 0;
    } else if (IsEqualGUID(&subtype, &MFVideoFormat_YUY2) && cur_len >= needed * 2) {
        for (size_t i = 0; i < needed; ++i) {
            out_gray[i] = data[i * 2];
        }
        rc = 0;
    } else if (IsEqualGUID(&subtype, &MFVideoFormat_RGB32) && cur_len >= needed * 4) {
        for (size_t i = 0; i < needed; ++i) {
            uint32_t b = data[i * 4 + 0];
            uint32_t g = data[i * 4 + 1];
            uint32_t r = data[i * 4 + 2];
            out_gray[i] = (uint8_t)((r * 77u + g * 150u + b * 29u + 128u) >> 8);
        }
        rc = 0;
    } else if (cur_len >= needed) {
        /* Safe fallback: copy leading luma plane only if byte count fits. */
        memcpy(out_gray, data, needed);
        rc = 0;
    } else {
        copy_err(err_buf, err_cap, "Received truncated/unsupported camera pixel buffer.", S_OK);
        rc = -5;
    }

    IMFMediaBuffer_Unlock(buffer);
    if (rc == 0) {
        *out_w = frame_w;
        *out_h = frame_h;
    }

cleanup:
    if (buffer) {
        IMFMediaBuffer_Release(buffer);
    }
    if (sample) {
        IMFSample_Release(sample);
    }
    if (cur_type) {
        IMFMediaType_Release(cur_type);
    }
    if (req_type) {
        IMFMediaType_Release(req_type);
    }
    if (reader) {
        IMFSourceReader_Release(reader);
    }
    if (source) {
        IMFMediaSource_Shutdown(source);
        IMFMediaSource_Release(source);
    }
    if (devices) {
        for (UINT32 i = 0; i < count; ++i) {
            if (devices[i]) {
                IMFActivate_Release(devices[i]);
            }
        }
        CoTaskMemFree(devices);
    }
    if (attrs) {
        IMFAttributes_Release(attrs);
    }
    MFShutdown();
    if (com_uninit) {
        CoUninitialize();
    }
    return rc;
}
