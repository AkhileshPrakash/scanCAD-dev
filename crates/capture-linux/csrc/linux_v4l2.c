#define _POSIX_C_SOURCE 200809L
#include <errno.h>
#include <fcntl.h>
#include <linux/videodev2.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/select.h>
#include <sys/stat.h>
#include <unistd.h>

/* Return codes aligned with scancad_capture_linux::map_v4l2_error_code:
 *   0  ok
 *  -1  invalid arg / generic io
 *  -2  not found (ENODEV / ENOENT)
 *  -3  disconnected during capture
 *  -4  permission denied (EACCES / EPERM)
 *  -5  device busy (EBUSY)
 *  -6  frame too large for caller buffer
 *  -7  timeout waiting for frame
 *  -8  unsupported pixel format
 */

static void copy_err(char *buf, size_t cap, const char *msg) {
    if (!buf || cap == 0) return;
    snprintf(buf, cap, "%s", msg ? msg : "unknown v4l2 error");
}

static void json_escape(const char *src, char *dst, size_t cap) {
    size_t j = 0;
    if (!dst || cap == 0) return;
    for (size_t i = 0; src && src[i] != '\0' && j + 2 < cap; ++i) {
        unsigned char c = (unsigned char)src[i];
        if (c == '"' || c == '\\') {
            dst[j++] = '\\';
            dst[j++] = (char)c;
        } else if (c >= 0x20 && c < 0x7f) {
            dst[j++] = (char)c;
        }
    }
    dst[j] = '\0';
}

static int map_errno(int err) {
    if (err == ENODEV || err == ENOENT) return -2;
    if (err == EACCES || err == EPERM) return -4;
    if (err == EBUSY) return -5;
    if (err == ETIMEDOUT || err == EAGAIN) return -7;
    return -1;
}

static int xioctl(int fd, unsigned long req, void *arg) {
    int r;
    do {
        r = ioctl(fd, req, arg);
    } while (r == -1 && errno == EINTR);
    return r;
}

int scancad_v4l2_list_cameras(uint8_t *out_json, size_t out_cap) {
    if (!out_json || out_cap < 4) return -1;
    size_t pos = 0;
    int count = 0;
    int saw_perm = 0;
    char *out = (char *)out_json;
    out[pos++] = '[';
    out[pos] = '\0';

    for (int idx = 0; idx < 32; ++idx) {
        char path[32];
        snprintf(path, sizeof(path), "/dev/video%d", idx);
        struct stat st;
        if (stat(path, &st) != 0) continue;

        int fd = open(path, O_RDONLY | O_NONBLOCK);
        if (fd < 0) {
            if (errno == EACCES || errno == EPERM) saw_perm = 1;
            continue;
        }

        struct v4l2_capability cap;
        memset(&cap, 0, sizeof(cap));
        if (xioctl(fd, VIDIOC_QUERYCAP, &cap) == 0) {
            uint32_t caps = (cap.capabilities & V4L2_CAP_DEVICE_CAPS)
                                ? cap.device_caps
                                : cap.capabilities;
            if (caps & V4L2_CAP_VIDEO_CAPTURE) {
                char esc_card[160];
                char esc_bus[160];
                char entry[480];
                json_escape((const char *)cap.card, esc_card, sizeof(esc_card));
                json_escape((const char *)cap.bus_info, esc_bus, sizeof(esc_bus));
                int n = snprintf(
                    entry,
                    sizeof(entry),
                    "%s{\"index\":%d,\"path\":\"%s\",\"name\":\"%s\",\"bus\":\"%s\"}",
                    count > 0 ? "," : "",
                    idx,
                    path,
                    esc_card[0] ? esc_card : path,
                    esc_bus
                );
                if (n > 0 && pos + (size_t)n + 2 < out_cap) {
                    memcpy(out + pos, entry, (size_t)n);
                    pos += (size_t)n;
                    out[pos] = '\0';
                    count++;
                }
            }
        }
        close(fd);
    }

    if (pos + 2 <= out_cap) {
        out[pos++] = ']';
        out[pos] = '\0';
    }
    if (count == 0 && saw_perm) return -4;
    return count;
}

int scancad_v4l2_capture_gray_frame(
    const char *dev_path,
    uint32_t preferred_w,
    uint32_t preferred_h,
    uint8_t *out_gray,
    size_t out_cap,
    uint32_t *out_w,
    uint32_t *out_h,
    uint8_t *err_buf,
    size_t err_cap
) {
    if (!dev_path || !out_gray || !out_w || !out_h || out_cap == 0) {
        copy_err((char *)err_buf, err_cap, "Invalid V4L2 capture arguments");
        return -1;
    }

    int fd = open(dev_path, O_RDWR | O_NONBLOCK);
    if (fd < 0) {
        int e = errno;
        copy_err((char *)err_buf, err_cap, strerror(e));
        return map_errno(e);
    }

    struct v4l2_capability cap;
    memset(&cap, 0, sizeof(cap));
    if (xioctl(fd, VIDIOC_QUERYCAP, &cap) < 0) {
        int e = errno;
        copy_err((char *)err_buf, err_cap, strerror(e));
        close(fd);
        return map_errno(e);
    }

    struct v4l2_format fmt;
    memset(&fmt, 0, sizeof(fmt));
    fmt.type = V4L2_BUF_TYPE_VIDEO_CAPTURE;
    fmt.fmt.pix.width = preferred_w ? preferred_w : 1280;
    fmt.fmt.pix.height = preferred_h ? preferred_h : 720;
    fmt.fmt.pix.pixelformat = V4L2_PIX_FMT_YUYV;
    fmt.fmt.pix.field = V4L2_FIELD_NONE;

    if (xioctl(fd, VIDIOC_S_FMT, &fmt) < 0) {
        /* Fallback to device default format */
        memset(&fmt, 0, sizeof(fmt));
        fmt.type = V4L2_BUF_TYPE_VIDEO_CAPTURE;
        if (xioctl(fd, VIDIOC_G_FMT, &fmt) < 0) {
            int e = errno;
            copy_err((char *)err_buf, err_cap, strerror(e));
            close(fd);
            return map_errno(e);
        }
    }

    uint32_t w = fmt.fmt.pix.width;
    uint32_t h = fmt.fmt.pix.height;
    uint32_t pixfmt = fmt.fmt.pix.pixelformat;
    if (w == 0 || h == 0) {
        copy_err((char *)err_buf, err_cap, "Camera returned zero frame dimensions");
        close(fd);
        return -1;
    }
    size_t gray_len = (size_t)w * (size_t)h;
    if (gray_len > out_cap || gray_len / w != h) {
        copy_err((char *)err_buf, err_cap, "Captured frame exceeds caller buffer limit");
        close(fd);
        return -6;
    }

    size_t raw_cap = fmt.fmt.pix.sizeimage;
    if (raw_cap < gray_len) {
        raw_cap = (pixfmt == V4L2_PIX_FMT_YUYV) ? gray_len * 2 : gray_len * 3;
    }
    if (raw_cap > out_cap * 3) {
        copy_err((char *)err_buf, err_cap, "Raw camera frame exceeds bounded memory cap");
        close(fd);
        return -6;
    }

    uint8_t *raw = (uint8_t *)malloc(raw_cap);
    if (!raw) {
        copy_err((char *)err_buf, err_cap, "Out of memory allocating bounded raw buffer");
        close(fd);
        return -1;
    }

    fd_set fds;
    FD_ZERO(&fds);
    FD_SET(fd, &fds);
    struct timeval tv;
    tv.tv_sec = 2;
    tv.tv_usec = 0;

    int sel = select(fd + 1, &fds, NULL, NULL, &tv);
    if (sel == 0) {
        free(raw);
        close(fd);
        copy_err((char *)err_buf, err_cap, "Timed out waiting for V4L2 frame");
        return -7;
    }
    if (sel < 0) {
        int e = errno;
        free(raw);
        close(fd);
        copy_err((char *)err_buf, err_cap, strerror(e));
        return (e == ENODEV) ? -3 : map_errno(e);
    }

    ssize_t got = read(fd, raw, raw_cap);
    if (got < 0) {
        int e = errno;
        free(raw);
        close(fd);
        copy_err((char *)err_buf, err_cap, strerror(e));
        return (e == ENODEV || e == EIO) ? -3 : map_errno(e);
    }

    if (pixfmt == V4L2_PIX_FMT_GREY && (size_t)got >= gray_len) {
        memcpy(out_gray, raw, gray_len);
    } else if (pixfmt == V4L2_PIX_FMT_YUYV && (size_t)got >= gray_len * 2) {
        for (size_t i = 0; i < gray_len; ++i) {
            out_gray[i] = raw[i * 2];
        }
    } else {
        free(raw);
        close(fd);
        copy_err((char *)err_buf, err_cap, "Unsupported V4L2 pixel format (need GREY or YUYV)");
        return -8;
    }

    free(raw);
    close(fd);
    *out_w = w;
    *out_h = h;
    return 0;
}
