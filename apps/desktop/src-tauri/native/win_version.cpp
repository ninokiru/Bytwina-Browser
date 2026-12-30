// Small native helper: real Windows version for diagnostics.
// GetVersionExW can be virtualized by the compatibility manifest, so use
// RtlGetVersion from ntdll.dll instead. No user data crosses this boundary.
#include <windows.h>
#include <cstdint>

namespace {

struct OsVersionInfoW {
    ULONG dwOSVersionInfoSize;
    ULONG dwMajorVersion;
    ULONG dwMinorVersion;
    ULONG dwBuildNumber;
    ULONG dwPlatformId;
    WCHAR szCSDVersion[128];
};

using RtlGetVersionFn = LONG(WINAPI*)(OsVersionInfoW*);

}  // namespace

extern "C" int bytwina_windows_version(std::uint32_t* major,
                                       std::uint32_t* minor,
                                       std::uint32_t* build) {
    if (major == nullptr || minor == nullptr || build == nullptr) {
        return -1;
    }

    HMODULE ntdll = GetModuleHandleW(L"ntdll.dll");
    if (ntdll == nullptr) {
        return -1;
    }

    auto rtl_get_version =
        reinterpret_cast<RtlGetVersionFn>(GetProcAddress(ntdll, "RtlGetVersion"));
    if (rtl_get_version == nullptr) {
        return -1;
    }

    OsVersionInfoW info{};
    info.dwOSVersionInfoSize = sizeof(info);
    if (rtl_get_version(&info) != 0) {
        return -1;
    }

    *major = info.dwMajorVersion;
    *minor = info.dwMinorVersion;
    *build = info.dwBuildNumber;
    return 0;
}
