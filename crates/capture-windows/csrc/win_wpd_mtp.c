/*
 * Isolated Win32 Windows Portable Devices (WPD/MTP) discovery adapter for scanCAD by Nexvora.
 * License: Apache-2.0
 *
 * Discovers USB MTP phones (e.g., Samsung Galaxy M20 in File Transfer / MTP mode)
 * via standard Windows 10/11 ole32.dll + PortableDeviceApi COM interfaces.
 * Does NOT require ADB, developer mode, custom drivers, or a separate Android APK.
 */

#include <windows.h>
#include <portabledeviceapi.h>
#include <stddef.h>
#include <stdio.h>
#include <string.h>

/* Local GUID constants matching Windows SDK portabledeviceapi.h (omitted in some MinGW libs). */
static const GUID SCANCAD_CLSID_PortableDeviceManager = {
    0x0af10cec, 0x2ecd, 0x4b92, {0x95, 0x81, 0x34, 0xf6, 0xae, 0x06, 0x37, 0xf3}
};
static const GUID SCANCAD_IID_IPortableDeviceManager = {
    0xa1567595, 0x4c2f, 0x4574, {0xa6, 0xfa, 0xec, 0xef, 0x91, 0x7b, 0x9a, 0x40}
};

static size_t append_json_escaped_wpd(char *dst, size_t cap, size_t pos, const char *src) {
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

static void wpd_wide_to_utf8(const WCHAR *w, char *out, size_t cap) {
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

/*
 * Enumerates connected Windows Portable Devices (MTP/PTP phones and tablets).
 * Writes a JSON array to `out_json`:
 *   [{"id":"...","name":"...","manufacturer":"...","description":"..."}]
 * Returns device count (>= 0) on success, or negative error code on COM failure.
 */
int scancad_wpd_list_devices(char *out_json, size_t out_cap) {
    if (!out_json || out_cap < 4) {
        return -1;
    }
    out_json[0] = '[';
    out_json[1] = ']';
    out_json[2] = '\0';

    HRESULT hr_com = CoInitializeEx(NULL, COINIT_MULTITHREADED);
    int com_uninit = SUCCEEDED(hr_com);

    IPortableDeviceManager *mgr = NULL;
    PWSTR *ids = NULL;
    DWORD count = 0;
    int rc = 0;

    HRESULT hr = CoCreateInstance(
        &SCANCAD_CLSID_PortableDeviceManager,
        NULL,
        CLSCTX_INPROC_SERVER,
        &SCANCAD_IID_IPortableDeviceManager,
        (void **)&mgr
    );
    if (FAILED(hr) || !mgr) {
        rc = -2;
        goto cleanup;
    }

    hr = IPortableDeviceManager_GetDevices(mgr, NULL, &count);
    if (FAILED(hr)) {
        rc = -3;
        goto cleanup;
    }
    if (count == 0) {
        rc = 0;
        goto cleanup;
    }

    ids = (PWSTR *)CoTaskMemAlloc(sizeof(PWSTR) * count);
    if (!ids) {
        rc = -4;
        goto cleanup;
    }
    memset(ids, 0, sizeof(PWSTR) * count);

    hr = IPortableDeviceManager_GetDevices(mgr, ids, &count);
    if (FAILED(hr)) {
        rc = -5;
        goto cleanup;
    }

    size_t pos = 0;
    out_json[pos++] = '[';
    for (DWORD i = 0; i < count && pos + 64 < out_cap; ++i) {
        if (!ids[i]) {
            continue;
        }
        WCHAR w_name[256] = {0};
        WCHAR w_mfg[256] = {0};
        WCHAR w_desc[256] = {0};
        DWORD name_len = 255, mfg_len = 255, desc_len = 255;

        (void)IPortableDeviceManager_GetDeviceFriendlyName(mgr, ids[i], w_name, &name_len);
        (void)IPortableDeviceManager_GetDeviceManufacturer(mgr, ids[i], w_mfg, &mfg_len);
        (void)IPortableDeviceManager_GetDeviceDescription(mgr, ids[i], w_desc, &desc_len);

        char id_utf8[512] = "";
        char name_utf8[256] = "";
        char mfg_utf8[256] = "";
        char desc_utf8[256] = "";
        wpd_wide_to_utf8(ids[i], id_utf8, sizeof(id_utf8));
        wpd_wide_to_utf8(w_name, name_utf8, sizeof(name_utf8));
        wpd_wide_to_utf8(w_mfg, mfg_utf8, sizeof(mfg_utf8));
        wpd_wide_to_utf8(w_desc, desc_utf8, sizeof(desc_utf8));

        if (i > 0 && pos + 2 < out_cap) {
            out_json[pos++] = ',';
        }
        const char *p0 = "{\"id\":\"";
        size_t l0 = strlen(p0);
        if (pos + l0 < out_cap) {
            memcpy(out_json + pos, p0, l0);
            pos += l0;
        }
        pos = append_json_escaped_wpd(out_json, out_cap, pos, id_utf8);

        const char *p1 = "\",\"name\":\"";
        size_t l1 = strlen(p1);
        if (pos + l1 < out_cap) {
            memcpy(out_json + pos, p1, l1);
            pos += l1;
        }
        pos = append_json_escaped_wpd(out_json, out_cap, pos, name_utf8);

        const char *p2 = "\",\"manufacturer\":\"";
        size_t l2 = strlen(p2);
        if (pos + l2 < out_cap) {
            memcpy(out_json + pos, p2, l2);
            pos += l2;
        }
        pos = append_json_escaped_wpd(out_json, out_cap, pos, mfg_utf8);

        const char *p3 = "\",\"description\":\"";
        size_t l3 = strlen(p3);
        if (pos + l3 < out_cap) {
            memcpy(out_json + pos, p3, l3);
            pos += l3;
        }
        pos = append_json_escaped_wpd(out_json, out_cap, pos, desc_utf8);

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
    rc = (int)count;

cleanup:
    if (ids) {
        for (DWORD i = 0; i < count; ++i) {
            if (ids[i]) {
                CoTaskMemFree(ids[i]);
            }
        }
        CoTaskMemFree(ids);
    }
    if (mgr) {
        IPortableDeviceManager_Release(mgr);
    }
    if (com_uninit) {
        CoUninitialize();
    }
    return rc;
}
