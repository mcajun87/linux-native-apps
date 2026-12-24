#include <jni.h>
#include <cstring>
#include <cstdint>
#include <vector>
#include <string>
#include "All.h"
#include "MACLib.h"
using namespace APE;

static std::wstring utf8ToWide(JNIEnv* env, jstring jstr) {
    const char* path = env->GetStringUTFChars(jstr, nullptr);
    std::wstring wpath;
    if (path) {
        for (const unsigned char* p = (const unsigned char*)path; *p; ) {
            unsigned int c = *p++;
            if (c < 0x80) { wpath.push_back((wchar_t)c); }
            else if ((c & 0xE0) == 0xC0 && *p) { c = ((c & 0x1F) << 6) | (*p++ & 0x3F); wpath.push_back((wchar_t)c); }
            else if ((c & 0xF0) == 0xE0 && p[0] && p[1]) { c = ((c & 0x0F) << 12) | ((p[0] & 0x3F) << 6) | (p[1] & 0x3F); p += 2; wpath.push_back((wchar_t)c); }
            else if ((c & 0xF8) == 0xF0 && p[0] && p[1] && p[2]) { c = ((c & 0x07) << 18) | ((p[0] & 0x3F) << 12) | ((p[1] & 0x3F) << 6) | (p[2] & 0x3F); p += 3; wpath.push_back((wchar_t)c); }
        }
        env->ReleaseStringUTFChars(jstr, path);
    }
    return wpath;
}
struct ApeHandle {
    IAPEDecompress* dec;
    int channels, rate, bits, bytesPerSample, blockAlign;
    int64_t totalBlocks;
};
extern "C" JNIEXPORT jlong JNICALL
Java_com_foobar_plus_ApeNative_nativeOpen(JNIEnv* env, jclass, jstring jpath) {
    const char* path = env->GetStringUTFChars(jpath, nullptr);
    std::wstring wpath;
    for (const unsigned char* p = (const unsigned char*)path; *p; ) {
        unsigned int c = *p++;
        if (c < 0x80) { wpath.push_back((wchar_t)c); }
        else if ((c & 0xE0) == 0xC0 && *p) { c = ((c & 0x1F) << 6) | (*p++ & 0x3F); wpath.push_back((wchar_t)c); }
        else if ((c & 0xF0) == 0xE0 && p[0] && p[1]) { c = ((c & 0x0F) << 12) | ((p[0] & 0x3F) << 6) | (p[1] & 0x3F); p += 2; wpath.push_back((wchar_t)c); }
        else if ((c & 0xF8) == 0xF0 && p[0] && p[1] && p[2]) { c = ((c & 0x07) << 18) | ((p[0] & 0x3F) << 12) | ((p[1] & 0x3F) << 6) | (p[2] & 0x3F); p += 3; wpath.push_back((wchar_t)c); }
    }
    int err = 0;
    IAPEDecompress* dec = CreateIAPEDecompress(wpath.c_str(), &err, true, true, false);
    env->ReleaseStringUTFChars(jpath, path);
    if (!dec) return 0;
    ApeHandle* h = new ApeHandle();
    h->dec = dec;
    h->channels = (int)dec->GetInfo(IAPEDecompress::APE_INFO_CHANNELS);
    h->rate = (int)dec->GetInfo(IAPEDecompress::APE_INFO_SAMPLE_RATE);
    h->bits = (int)dec->GetInfo(IAPEDecompress::APE_INFO_BITS_PER_SAMPLE);
    h->bytesPerSample = (int)dec->GetInfo(IAPEDecompress::APE_INFO_BYTES_PER_SAMPLE);
    h->blockAlign = (int)dec->GetInfo(IAPEDecompress::APE_INFO_BLOCK_ALIGN);
    h->totalBlocks = dec->GetInfo(IAPEDecompress::APE_INFO_TOTAL_BLOCKS);
    return (jlong)(uintptr_t)h;
}
extern "C" JNIEXPORT jintArray JNICALL
Java_com_foobar_plus_ApeNative_nativeInfo(JNIEnv* env, jclass, jlong jh) {
    ApeHandle* h = (ApeHandle*)(uintptr_t)jh;
    if (!h) return nullptr;
    IAPEDecompress* d = h->dec;
    jint vals[9];
    vals[0] = h->channels; vals[1] = h->rate; vals[2] = h->bits; vals[3] = (jint)h->totalBlocks;
    vals[4] = h->blockAlign;
    vals[5] = (jint)d->GetInfo(IAPEDecompress::APE_INFO_FILE_VERSION);
    vals[6] = (jint)d->GetInfo(IAPEDecompress::APE_INFO_COMPRESSION_LEVEL);
    vals[7] = (jint)d->GetInfo(IAPEDecompress::APE_INFO_LENGTH_MS);
    vals[8] = (jint)d->GetInfo(IAPEDecompress::APE_INFO_AVERAGE_BITRATE);
    jintArray out = env->NewIntArray(9);
    env->SetIntArrayRegion(out, 0, 9, vals);
    return out;
}
extern "C" JNIEXPORT jint JNICALL
Java_com_foobar_plus_ApeNative_nativeRead(JNIEnv* env, jclass, jlong jh, jbyteArray jout, jint maxBlocks) {
    ApeHandle* h = (ApeHandle*)(uintptr_t)jh;
    if (!h || maxBlocks <= 0) return 0;
    int outBytes = maxBlocks * h->channels * 2;
    int rawBytes = maxBlocks * h->blockAlign;
    std::vector<unsigned char> raw(rawBytes);
    int64_t got = 0;
    h->dec->GetData(raw.data(), maxBlocks, &got);
    if (got <= 0) return 0;
    jbyte* out = env->GetByteArrayElements(jout, nullptr);
    if (!out) return 0;
    if (h->bytesPerSample == 2) {
        int n = (int)got * h->channels * 2;
        if (n > outBytes) n = outBytes;
        memcpy(out, raw.data(), n);
    } else {
        int samples = (int)got * h->channels;
        if (samples * 2 > outBytes) samples = outBytes / 2;
        for (int i = 0; i < samples; i++) {
            const unsigned char* p = raw.data() + (size_t)i * h->bytesPerSample;
            int16_t v;
            if (h->bytesPerSample >= 3) { v = (int16_t)((p[h->bytesPerSample - 1] << 8) | p[h->bytesPerSample - 2]); }
            else v = (int16_t)((int8_t)p[0] << 8);
            out[i * 2] = (jbyte)(v & 0xff);
            out[i * 2 + 1] = (jbyte)((v >> 8) & 0xff);
        }
    }
    env->ReleaseByteArrayElements(jout, out, 0);
    return (jint)got;
}
extern "C" JNIEXPORT jint JNICALL
Java_com_foobar_plus_ApeNative_nativeSeek(JNIEnv*, jclass, jlong jh, jlong block) {
    ApeHandle* h = (ApeHandle*)(uintptr_t)jh;
    if (!h) return -1;
    return (jint)h->dec->Seek(block);
}
extern "C" JNIEXPORT void JNICALL
Java_com_foobar_plus_ApeNative_nativeClose(JNIEnv*, jclass, jlong jh) {
    ApeHandle* h = (ApeHandle*)(uintptr_t)jh;
    if (h) { delete h->dec; delete h; }
}

extern "C" JNIEXPORT jint JNICALL
Java_com_foobar_plus_ApeNative_nativeCompress(JNIEnv* env, jclass, jstring jwav, jstring jape, jint level, jint threads) {
    std::wstring in = utf8ToWide(env, jwav);
    std::wstring out = utf8ToWide(env, jape);
    if (in.empty() || out.empty()) return -1;
    int t = threads > 0 ? (int)threads : 4;
    return (jint)CompressFileW(in.c_str(), out.c_str(), (int)level, nullptr, t);
}
extern "C" JNIEXPORT jint JNICALL
Java_com_foobar_plus_ApeNative_nativeDecompress(JNIEnv* env, jclass, jstring jape, jstring jwav, jint threads) {
    std::wstring in = utf8ToWide(env, jape);
    std::wstring out = utf8ToWide(env, jwav);
    if (in.empty() || out.empty()) return -1;
    int t = threads > 0 ? (int)threads : 4;
    return (jint)DecompressFileW(in.c_str(), out.c_str(), nullptr, t);
}
extern "C" JNIEXPORT jint JNICALL
Java_com_foobar_plus_ApeNative_nativeVerify(JNIEnv* env, jclass, jstring jape, jint quick, jint threads) {
    std::wstring in = utf8ToWide(env, jape);
    if (in.empty()) return -1;
    int t = threads > 0 ? (int)threads : 4;
    return (jint)VerifyFileW(in.c_str(), nullptr, quick != 0, t);
}
