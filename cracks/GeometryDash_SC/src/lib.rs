// lib.rs — Полный Steam API Emulator для Geometry Dash
use std::ffi::{c_char, c_void};
use std::fs::OpenOptions;
use std::io::Write;
use core::arch::x86_64::_mm_setzero_ps;

fn log(msg: &str) {
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open("steam_proxy_log.txt") {
        let _ = writeln!(f, "{}", msg);
    }
}

#[no_mangle]
pub unsafe extern "C" fn fake_method() -> usize {
    let _ = _mm_setzero_ps(); 
    1 
}

static mut FAKE_VTABLE: [usize; 200] = [0; 200];
static mut FAKE_INTERFACE: [usize; 1] = [0; 1];
static mut FAKE_CONTEXT: [usize; 64] = [0; 64];

// ==========================================
// STEAM INTERNAL (Точки входа)
// ==========================================

#[no_mangle]
pub unsafe extern "C" fn SteamInternal_SteamAPI_Init(
    _pszVersion: *const c_char,
    phSteamPipe: *mut i32,
    _pErrorMsg: *mut c_char,
    _cbErrorMsg: usize,
) -> i32 {
    log("SteamInternal_SteamAPI_Init: Успех.");
    if !phSteamPipe.is_null() { *phSteamPipe = 1; }
    0 
}

#[no_mangle]
pub unsafe extern "C" fn SteamInternal_SteamAPI_Shutdown() {}

#[no_mangle]
pub unsafe extern "C" fn SteamInternal_ContextInit(_pContextInitData: *mut c_void) -> *mut c_void {
    &FAKE_CONTEXT as *const _ as *mut c_void
}

#[no_mangle]
pub unsafe extern "C" fn SteamInternal_CreateInterface(_: *const c_char) -> *mut c_void {
    &FAKE_INTERFACE as *const _ as *mut c_void
}

#[no_mangle]
pub unsafe extern "C" fn SteamInternal_FindOrCreateUserInterface(_: i32, _: *const c_char) -> *mut c_void {
    &FAKE_INTERFACE as *const _ as *mut c_void
}

#[no_mangle]
pub unsafe extern "C" fn SteamInternal_FindOrCreateGameServerInterface(_: i32, _: *const c_char) -> *mut c_void {
    &FAKE_INTERFACE as *const _ as *mut c_void
}

// ==========================================
// БАЗОВЫЕ STEAM API (Без логов для FPS)
// ==========================================

#[no_mangle] pub extern "C" fn SteamAPI_Init() -> bool { true }
#[no_mangle] pub extern "C" fn SteamAPI_InitSafe() -> bool { true }
#[no_mangle] pub extern "C" fn SteamAPI_Shutdown() {}
#[no_mangle] pub extern "C" fn SteamAPI_RunCallbacks() {}
#[no_mangle] pub extern "C" fn SteamAPI_RegisterCallback(_: *mut c_void, _: i32) {}
#[no_mangle] pub extern "C" fn SteamAPI_UnregisterCallback(_: *mut c_void) {}
#[no_mangle] pub extern "C" fn SteamAPI_RegisterCallResult(_: *mut c_void, _: u64) {}
#[no_mangle] pub extern "C" fn SteamAPI_UnregisterCallResult(_: *mut c_void, _: u64) {}
#[no_mangle] pub extern "C" fn SteamAPI_GetHSteamUser() -> i32 { 1 }
#[no_mangle] pub extern "C" fn SteamAPI_GetHSteamPipe() -> i32 { 1 }
#[no_mangle] pub extern "C" fn SteamAPI_RestartAppIfNecessary(_: u32) -> bool { false }

// ==========================================
// ПОЛУЧЕНИЕ ИНТЕРФЕЙСОВ
// ==========================================

#[no_mangle] pub unsafe extern "C" fn SteamAPI_SteamApps_v008() -> *mut c_void { &FAKE_INTERFACE as *const _ as *mut c_void }
#[no_mangle] pub unsafe extern "C" fn SteamAPI_SteamUser_v021() -> *mut c_void { &FAKE_INTERFACE as *const _ as *mut c_void }
#[no_mangle] pub unsafe extern "C" fn SteamAPI_SteamUserStats_v012() -> *mut c_void { &FAKE_INTERFACE as *const _ as *mut c_void }
#[no_mangle] pub unsafe extern "C" fn SteamAPI_SteamUtils_v010() -> *mut c_void { &FAKE_INTERFACE as *const _ as *mut c_void }
#[no_mangle] pub unsafe extern "C" fn SteamAPI_SteamRemoteStorage_v016() -> *mut c_void { &FAKE_INTERFACE as *const _ as *mut c_void }
#[no_mangle] pub unsafe extern "C" fn SteamAPI_SteamFriends_v017() -> *mut c_void { &FAKE_INTERFACE as *const _ as *mut c_void }
#[no_mangle] pub unsafe extern "C" fn SteamAPI_SteamGameServer_v015() -> *mut c_void { &FAKE_INTERFACE as *const _ as *mut c_void }
#[no_mangle] pub unsafe extern "C" fn SteamAPI_SteamGameServerStats_v001() -> *mut c_void { &FAKE_INTERFACE as *const _ as *mut c_void }

// ==========================================
// МЕТОДЫ ИНТЕРФЕЙСОВ (Прямые вызовы)
// ==========================================

#[no_mangle] pub extern "C" fn SteamAPI_ISteamApps_BIsSubscribedApp(_: *mut c_void, _: u32) -> bool { log("Проверка лицензии (BIsSubscribedApp) -> OK"); true }
#[no_mangle] pub extern "C" fn SteamAPI_ISteamApps_BIsSubscribed(_: *mut c_void) -> bool { true }
#[no_mangle] pub extern "C" fn SteamAPI_ISteamApps_BIsDlcInstalled(_: *mut c_void, _: u32) -> bool { true }
#[no_mangle] pub extern "C" fn SteamAPI_ISteamApps_GetAppID(_: *mut c_void) -> u32 { 322170 }

#[no_mangle] pub extern "C" fn SteamAPI_ISteamUser_GetSteamID(_: *mut c_void) -> u64 { 76561198000000000 }
#[no_mangle] pub extern "C" fn SteamAPI_ISteamUser_BLoggedOn(_: *mut c_void) -> bool { true }

#[no_mangle] pub extern "C" fn SteamAPI_ISteamUserStats_RequestCurrentStats(_: *mut c_void) -> bool { log("Запрос статистики -> OK"); true }
#[no_mangle] pub extern "C" fn SteamAPI_ISteamUserStats_StoreStats(_: *mut c_void) -> bool { true }
#[no_mangle] pub extern "C" fn SteamAPI_ISteamUserStats_SetAchievement(_: *mut c_void, _: *const c_char) -> bool { true }
#[no_mangle] pub extern "C" fn SteamAPI_ISteamUserStats_GetAchievement(_: *mut c_void, _: *const c_char, _: *mut bool) -> bool { false }
#[no_mangle] pub extern "C" fn SteamAPI_ISteamUserStats_GetStatInt32(_: *mut c_void, _: *const c_char, _: *mut i32) -> bool { false }
#[no_mangle] pub extern "C" fn SteamAPI_ISteamUserStats_GetStatFloat(_: *mut c_void, _: *const c_char, _: *mut f32) -> bool { false }
#[no_mangle] pub extern "C" fn SteamAPI_ISteamUserStats_SetStatInt32(_: *mut c_void, _: *const c_char, _: i32) -> bool { true }
#[no_mangle] pub extern "C" fn SteamAPI_ISteamUserStats_SetStatFloat(_: *mut c_void, _: *const c_char, _: f32) -> bool { true }

// ==========================================
// DLL MAIN
// ==========================================
#[no_mangle]
pub extern "system" fn DllMain(_: *mut c_void, reason: u32, _: *mut c_void) -> bool {
    if reason == 1 {
        unsafe {
            for i in 0..200 {
                FAKE_VTABLE[i] = fake_method as usize;
            }
            FAKE_INTERFACE[0] = &FAKE_VTABLE as *const _ as usize;
            let intf_ptr = &FAKE_INTERFACE as *const _ as usize;
            for i in 0..64 {
                FAKE_CONTEXT[i] = intf_ptr;
            }
        }
        log("DLL загружена. Кряк готов к работе.");
    }
    true
}