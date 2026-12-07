// lib.rs — Steam API Emulator для Among Us (AppID 945360)
// v3: Offline mode — игра думает что Steam не залогинен,
// пропускает авторизацию, попадает в Guest/Local режим без ошибки.

use std::ffi::{c_char, c_void};
use std::fs::OpenOptions;
use std::io::Write;
use core::arch::x86_64::_mm_setzero_ps;

const AMONG_US_APPID: u32 = 945360;
const FAKE_STEAM_ID: u64 = 76561198000000000;

// ==========================================
// LOGGING
// ==========================================

fn log(msg: &str) {
    if let Ok(mut f) = OpenOptions::new()
        .create(true)
        .append(true)
        .open("steam_proxy_log.txt")
    {
        let _ = writeln!(f, "{}", msg);
    }
}

// ==========================================
// FAKE VTABLE / INTERFACE
// ==========================================

#[no_mangle]
pub unsafe extern "C" fn fake_method() -> usize {
    let _ = _mm_setzero_ps();
    1
}

static mut FAKE_VTABLE: [usize; 200] = [0; 200];
static mut FAKE_INTERFACE: [usize; 1] = [0; 1];
static mut FAKE_CONTEXT: [usize; 64] = [0; 64];

// ==========================================
// CALLBACK SYSTEM (инфраструктура, ничего не dispatch'им)
// ==========================================

const MAX_CB: usize = 128;
const MAX_CR: usize = 128;

static mut CB_PTR: [usize; MAX_CB] = [0; MAX_CB];
static mut CB_ID: [i32; MAX_CB] = [0; MAX_CB];
static mut CB_N: usize = 0;

static mut CR_PTR: [usize; MAX_CR] = [0; MAX_CR];
static mut CR_HANDLE: [u64; MAX_CR] = [0; MAX_CR];
static mut CR_N: usize = 0;

// ==========================================
// STEAM INTERNAL
// ==========================================

#[no_mangle]
pub unsafe extern "C" fn SteamInternal_SteamAPI_Init(
    _pszVersion: *const c_char,
    phSteamPipe: *mut i32,
    _pErrorMsg: *mut c_char,
    _cbErrorMsg: usize,
) -> i32 {
    log("SteamInternal_SteamAPI_Init: OK");
    if !phSteamPipe.is_null() {
        *phSteamPipe = 1;
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn SteamInternal_SteamAPI_Shutdown() {}

#[no_mangle]
pub unsafe extern "C" fn SteamInternal_ContextInit(
    _pContextInitData: *mut c_void,
) -> *mut c_void {
    &FAKE_CONTEXT as *const _ as *mut c_void
}

#[no_mangle]
pub unsafe extern "C" fn SteamInternal_CreateInterface(
    _: *const c_char,
) -> *mut c_void {
    &FAKE_INTERFACE as *const _ as *mut c_void
}

#[no_mangle]
pub unsafe extern "C" fn SteamInternal_FindOrCreateUserInterface(
    _: i32,
    _: *const c_char,
) -> *mut c_void {
    &FAKE_INTERFACE as *const _ as *mut c_void
}

#[no_mangle]
pub unsafe extern "C" fn SteamInternal_FindOrCreateGameServerInterface(
    _: i32,
    _: *const c_char,
) -> *mut c_void {
    &FAKE_INTERFACE as *const _ as *mut c_void
}

// ==========================================
// БАЗОВЫЕ STEAM API
// ==========================================

#[no_mangle]
pub extern "C" fn SteamAPI_Init() -> bool {
    log("SteamAPI_Init: OK");
    true
}

#[no_mangle]
pub extern "C" fn SteamAPI_InitSafe() -> bool {
    true
}

#[no_mangle]
pub extern "C" fn SteamAPI_Shutdown() {}

#[no_mangle]
pub extern "C" fn SteamAPI_RunCallbacks() {
    // Offline mode: никаких callback'ов не dispatch'им.
    // Игра не ждёт auth response → не показывает ошибку.
}

#[no_mangle]
pub unsafe extern "C" fn SteamAPI_RegisterCallback(pCallback: *mut c_void, iCallback: i32) {
    if CB_N < MAX_CB && !pCallback.is_null() {
        CB_PTR[CB_N] = pCallback as usize;
        CB_ID[CB_N] = iCallback;
        CB_N += 1;
    }
}

#[no_mangle]
pub unsafe extern "C" fn SteamAPI_UnregisterCallback(pCallback: *mut c_void) {
    let ptr = pCallback as usize;
    let mut i = 0;
    while i < CB_N {
        if CB_PTR[i] == ptr {
            for j in i..CB_N - 1 {
                CB_PTR[j] = CB_PTR[j + 1];
                CB_ID[j] = CB_ID[j + 1];
            }
            CB_N -= 1;
            return;
        }
        i += 1;
    }
}

#[no_mangle]
pub unsafe extern "C" fn SteamAPI_RegisterCallResult(pCallback: *mut c_void, hAPICall: u64) {
    if CR_N < MAX_CR && !pCallback.is_null() {
        CR_PTR[CR_N] = pCallback as usize;
        CR_HANDLE[CR_N] = hAPICall;
        CR_N += 1;
    }
}

#[no_mangle]
pub unsafe extern "C" fn SteamAPI_UnregisterCallResult(pCallback: *mut c_void, _hAPICall: u64) {
    let ptr = pCallback as usize;
    let mut i = 0;
    while i < CR_N {
        if CR_PTR[i] == ptr {
            for j in i..CR_N - 1 {
                CR_PTR[j] = CR_PTR[j + 1];
                CR_HANDLE[j] = CR_HANDLE[j + 1];
            }
            CR_N -= 1;
            return;
        }
        i += 1;
    }
}

#[no_mangle]
pub extern "C" fn SteamAPI_GetHSteamUser() -> i32 {
    1
}

#[no_mangle]
pub extern "C" fn SteamAPI_GetHSteamPipe() -> i32 {
    1
}

#[no_mangle]
pub extern "C" fn SteamAPI_RestartAppIfNecessary(_: u32) -> bool {
    false
}

#[no_mangle]
pub extern "C" fn SteamAPI_IsSteamRunning() -> bool {
    true
}

#[no_mangle]
pub extern "C" fn SteamAPI_ReleaseCurrentThreadMemory() {}

// ==========================================
// ПОЛУЧЕНИЕ ИНТЕРФЕЙСОВ
// ==========================================

#[no_mangle]
pub unsafe extern "C" fn SteamAPI_SteamApps_v008() -> *mut c_void {
    &FAKE_INTERFACE as *const _ as *mut c_void
}

#[no_mangle]
pub unsafe extern "C" fn SteamAPI_SteamUser_v021() -> *mut c_void {
    &FAKE_INTERFACE as *const _ as *mut c_void
}

#[no_mangle]
pub unsafe extern "C" fn SteamAPI_SteamUser_v023() -> *mut c_void {
    &FAKE_INTERFACE as *const _ as *mut c_void
}

#[no_mangle]
pub unsafe extern "C" fn SteamAPI_SteamUserStats_v012() -> *mut c_void {
    &FAKE_INTERFACE as *const _ as *mut c_void
}

#[no_mangle]
pub unsafe extern "C" fn SteamAPI_SteamUtils_v010() -> *mut c_void {
    &FAKE_INTERFACE as *const _ as *mut c_void
}

#[no_mangle]
pub unsafe extern "C" fn SteamAPI_SteamRemoteStorage_v016() -> *mut c_void {
    &FAKE_INTERFACE as *const _ as *mut c_void
}

#[no_mangle]
pub unsafe extern "C" fn SteamAPI_SteamFriends_v017() -> *mut c_void {
    &FAKE_INTERFACE as *const _ as *mut c_void
}

#[no_mangle]
pub unsafe extern "C" fn SteamAPI_SteamGameServer_v015() -> *mut c_void {
    &FAKE_INTERFACE as *const _ as *mut c_void
}

#[no_mangle]
pub unsafe extern "C" fn SteamAPI_SteamGameServerStats_v001() -> *mut c_void {
    &FAKE_INTERFACE as *const _ as *mut c_void
}

#[no_mangle]
pub unsafe extern "C" fn SteamAPI_SteamNetworking_v006() -> *mut c_void {
    &FAKE_INTERFACE as *const _ as *mut c_void
}

#[no_mangle]
pub unsafe extern "C" fn SteamAPI_SteamMatchmaking_v009() -> *mut c_void {
    &FAKE_INTERFACE as *const _ as *mut c_void
}

// ==========================================
// ISteamApps
// ==========================================

#[no_mangle]
pub extern "C" fn SteamAPI_ISteamApps_BIsSubscribedApp(_: *mut c_void, app_id: u32) -> bool {
    log(&format!("BIsSubscribedApp({}) -> true", app_id));
    true
}

#[no_mangle]
pub extern "C" fn SteamAPI_ISteamApps_BIsSubscribed(_: *mut c_void) -> bool {
    true
}

#[no_mangle]
pub extern "C" fn SteamAPI_ISteamApps_BIsDlcInstalled(_: *mut c_void, _: u32) -> bool {
    true
}

#[no_mangle]
pub extern "C" fn SteamAPI_ISteamApps_GetAppID(_: *mut c_void) -> u32 {
    AMONG_US_APPID
}

#[no_mangle]
pub extern "C" fn SteamAPI_ISteamApps_GetCurrentGameLanguage(_: *mut c_void) -> *const c_char {
    b"english\0".as_ptr() as *const c_char
}

#[no_mangle]
pub extern "C" fn SteamAPI_ISteamApps_GetAvailableGameLanguages(_: *mut c_void) -> *const c_char {
    b"english,russian,french,german,spanish,portuguese,brazilian,polish,korean,japanese,schinese,tchinese\0"
        .as_ptr() as *const c_char
}

#[no_mangle]
pub extern "C" fn SteamAPI_ISteamApps_BIsVACBanned(_: *mut c_void) -> bool {
    false
}

#[no_mangle]
pub extern "C" fn SteamAPI_ISteamApps_GetEarliestPurchaseUnixTime(_: *mut c_void, _: u32) -> u32 {
    1600000000
}

// ==========================================
// ISteamUser — OFFLINE MODE (ключевое!)
// ==========================================

#[no_mangle]
pub extern "C" fn SteamAPI_ISteamUser_BLoggedOn(_: *mut c_void) -> bool {
    // FALSE = игра думает что юзер не залогинен в Steam.
    // Пропускает auth flow → Guest/Local режим без попапа.
    false
}

#[no_mangle]
pub extern "C" fn SteamAPI_ISteamUser_GetSteamID(_: *mut c_void) -> u64 {
    FAKE_STEAM_ID
}

#[no_mangle]
pub extern "C" fn SteamAPI_ISteamUser_GetHSteamUser(_: *mut c_void) -> i32 {
    1
}

#[no_mangle]
pub unsafe extern "C" fn SteamAPI_ISteamUser_GetAuthTicketForWebApi(
    _: *mut c_void,
    _pchIdentity: *const c_char,
) -> u32 {
    // 0 = k_HAuthTicketInvalid. Игра поймёт что auth недоступен.
    log("GetAuthTicketForWebApi -> 0 (offline)");
    0
}

#[no_mangle]
pub unsafe extern "C" fn SteamAPI_ISteamUser_GetAuthSessionTicket(
    _: *mut c_void,
    _pTicket: *mut c_void,
    _cbMaxTicket: i32,
    pcbTicket: *mut u32,
    _pIdentityRemote: *const c_void,
) -> u32 {
    log("GetAuthSessionTicket -> 0 (offline)");
    if !pcbTicket.is_null() {
        *pcbTicket = 0;
    }
    0
}

#[no_mangle]
pub extern "C" fn SteamAPI_ISteamUser_CancelAuthTicket(_: *mut c_void, _: u32) {}

#[no_mangle]
pub extern "C" fn SteamAPI_ISteamUser_BeginAuthSession(
    _: *mut c_void,
    _pAuthTicket: *const c_void,
    _cbAuthTicket: i32,
    _steamID: u64,
) -> i32 {
    // k_EBeginAuthSessionResultInvalidTicket = 1
    // Но лучше вернуть OK чтобы не блокировать локалку
    0
}

#[no_mangle]
pub extern "C" fn SteamAPI_ISteamUser_EndAuthSession(_: *mut c_void, _: u64) {}

#[no_mangle]
pub unsafe extern "C" fn SteamAPI_ISteamUser_RequestEncryptedAppTicket(
    _: *mut c_void,
    _pDataToInclude: *mut c_void,
    _cbDataToInclude: i32,
) -> u64 {
    0 // k_uAPICallInvalid
}

#[no_mangle]
pub unsafe extern "C" fn SteamAPI_ISteamUser_GetEncryptedAppTicket(
    _: *mut c_void,
    _pTicket: *mut c_void,
    _cbMaxTicket: i32,
    pcbTicket: *mut u32,
) -> bool {
    if !pcbTicket.is_null() {
        *pcbTicket = 0;
    }
    false
}

#[no_mangle]
pub extern "C" fn SteamAPI_ISteamUser_UserHasLicenseForApp(
    _: *mut c_void,
    _steamID: u64,
    _appID: u32,
) -> i32 {
    0 // k_EUserHasLicenseResultHasLicense
}

#[no_mangle]
pub extern "C" fn SteamAPI_ISteamUser_GetPlayerSteamLevel(_: *mut c_void) -> i32 {
    0
}

#[no_mangle]
pub extern "C" fn SteamAPI_ISteamUser_BIsBehindNAT(_: *mut c_void) -> bool {
    false
}

#[no_mangle]
pub extern "C" fn SteamAPI_ISteamUser_GetGameBadgeLevel(_: *mut c_void, _: i32, _: bool) -> i32 {
    0
}

#[no_mangle]
pub extern "C" fn SteamAPI_ISteamUser_BIsPhoneVerified(_: *mut c_void) -> bool {
    false
}

#[no_mangle]
pub extern "C" fn SteamAPI_ISteamUser_BIsTwoFactorEnabled(_: *mut c_void) -> bool {
    false
}

// ==========================================
// ISteamUserStats
// ==========================================

#[no_mangle]
pub extern "C" fn SteamAPI_ISteamUserStats_RequestCurrentStats(_: *mut c_void) -> bool {
    true
}

#[no_mangle]
pub extern "C" fn SteamAPI_ISteamUserStats_StoreStats(_: *mut c_void) -> bool {
    true
}

#[no_mangle]
pub extern "C" fn SteamAPI_ISteamUserStats_SetAchievement(_: *mut c_void, _: *const c_char) -> bool {
    true
}

#[no_mangle]
pub unsafe extern "C" fn SteamAPI_ISteamUserStats_GetAchievement(
    _: *mut c_void,
    _: *const c_char,
    achieved: *mut bool,
) -> bool {
    if !achieved.is_null() {
        *achieved = false;
    }
    true
}

#[no_mangle]
pub unsafe extern "C" fn SteamAPI_ISteamUserStats_GetStatInt32(
    _: *mut c_void,
    _: *const c_char,
    val: *mut i32,
) -> bool {
    if !val.is_null() {
        *val = 0;
    }
    true
}

#[no_mangle]
pub unsafe extern "C" fn SteamAPI_ISteamUserStats_GetStatFloat(
    _: *mut c_void,
    _: *const c_char,
    val: *mut f32,
) -> bool {
    if !val.is_null() {
        *val = 0.0;
    }
    true
}

#[no_mangle]
pub extern "C" fn SteamAPI_ISteamUserStats_SetStatInt32(
    _: *mut c_void,
    _: *const c_char,
    _: i32,
) -> bool {
    true
}

#[no_mangle]
pub extern "C" fn SteamAPI_ISteamUserStats_SetStatFloat(
    _: *mut c_void,
    _: *const c_char,
    _: f32,
) -> bool {
    true
}

#[no_mangle]
pub extern "C" fn SteamAPI_ISteamUserStats_ClearAchievement(_: *mut c_void, _: *const c_char) -> bool {
    true
}

// ==========================================
// ISteamUtils
// ==========================================

#[no_mangle]
pub extern "C" fn SteamAPI_ISteamUtils_GetAppID(_: *mut c_void) -> u32 {
    AMONG_US_APPID
}

#[no_mangle]
pub extern "C" fn SteamAPI_ISteamUtils_GetConnectedUniverse(_: *mut c_void) -> i32 {
    0 // k_EUniverseInvalid — offline
}

#[no_mangle]
pub extern "C" fn SteamAPI_ISteamUtils_GetServerRealTime(_: *mut c_void) -> u32 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as u32
}

#[no_mangle]
pub extern "C" fn SteamAPI_ISteamUtils_GetIPCountry(_: *mut c_void) -> *const c_char {
    b"US\0".as_ptr() as *const c_char
}

#[no_mangle]
pub extern "C" fn SteamAPI_ISteamUtils_IsOverlayEnabled(_: *mut c_void) -> bool {
    false
}

#[no_mangle]
pub extern "C" fn SteamAPI_ISteamUtils_IsSteamRunningOnSteamDeck(_: *mut c_void) -> bool {
    false
}

#[no_mangle]
pub unsafe extern "C" fn SteamAPI_ISteamUtils_IsAPICallCompleted(
    _: *mut c_void,
    _hSteamAPICall: u64,
    pbFailed: *mut bool,
) -> bool {
    if !pbFailed.is_null() {
        *pbFailed = true; // call failed (offline)
    }
    true // completed (with failure)
}

#[no_mangle]
pub unsafe extern "C" fn SteamAPI_ISteamUtils_GetAPICallResult(
    _: *mut c_void,
    _hSteamAPICall: u64,
    pCallback: *mut c_void,
    cubCallback: i32,
    _iCallbackExpected: i32,
    pbFailed: *mut bool,
) -> bool {
    if !pbFailed.is_null() {
        *pbFailed = true;
    }
    if !pCallback.is_null() && cubCallback > 0 {
        std::ptr::write_bytes(pCallback as *mut u8, 0, cubCallback as usize);
    }
    false // failed
}

#[no_mangle]
pub extern "C" fn SteamAPI_ISteamUtils_GetSecondsSinceAppActive(_: *mut c_void) -> u32 {
    0
}

#[no_mangle]
pub extern "C" fn SteamAPI_ISteamUtils_GetSecondsSinceComputerActive(_: *mut c_void) -> u32 {
    0
}

#[no_mangle]
pub extern "C" fn SteamAPI_ISteamUtils_IsSteamInBigPictureMode(_: *mut c_void) -> bool {
    false
}

#[no_mangle]
pub extern "C" fn SteamAPI_ISteamUtils_IsVRHeadsetStreamingEnabled(_: *mut c_void) -> bool {
    false
}

// ==========================================
// ISteamFriends
// ==========================================

#[no_mangle]
pub extern "C" fn SteamAPI_ISteamFriends_GetPersonaName(_: *mut c_void) -> *const c_char {
    b"Player\0".as_ptr() as *const c_char
}

#[no_mangle]
pub extern "C" fn SteamAPI_ISteamFriends_GetPersonaState(_: *mut c_void) -> i32 {
    0 // k_EPersonaStateOffline
}

#[no_mangle]
pub extern "C" fn SteamAPI_ISteamFriends_GetFriendCount(_: *mut c_void, _: i32) -> i32 {
    0
}

#[no_mangle]
pub extern "C" fn SteamAPI_ISteamFriends_GetFriendByIndex(_: *mut c_void, _: i32, _: i32) -> u64 {
    0
}

#[no_mangle]
pub extern "C" fn SteamAPI_ISteamFriends_GetFriendPersonaName(_: *mut c_void, _: u64) -> *const c_char {
    b"\0".as_ptr() as *const c_char
}

#[no_mangle]
pub extern "C" fn SteamAPI_ISteamFriends_SetRichPresence(
    _: *mut c_void,
    _: *const c_char,
    _: *const c_char,
) -> bool {
    true
}

#[no_mangle]
pub extern "C" fn SteamAPI_ISteamFriends_ClearRichPresence(_: *mut c_void) {}

#[no_mangle]
pub extern "C" fn SteamAPI_ISteamFriends_GetSmallFriendAvatar(_: *mut c_void, _: u64) -> i32 {
    0
}

#[no_mangle]
pub extern "C" fn SteamAPI_ISteamFriends_GetMediumFriendAvatar(_: *mut c_void, _: u64) -> i32 {
    0
}

#[no_mangle]
pub extern "C" fn SteamAPI_ISteamFriends_GetLargeFriendAvatar(_: *mut c_void, _: u64) -> i32 {
    0
}

// ==========================================
// ISteamMatchmaking
// ==========================================

#[no_mangle]
pub extern "C" fn SteamAPI_ISteamMatchmaking_GetNumLobbyMembers(_: *mut c_void, _: u64) -> i32 {
    0
}

#[no_mangle]
pub extern "C" fn SteamAPI_ISteamMatchmaking_GetLobbyMemberByIndex(
    _: *mut c_void,
    _: u64,
    _: i32,
) -> u64 {
    0
}

#[no_mangle]
pub extern "C" fn SteamAPI_ISteamMatchmaking_GetLobbyData(
    _: *mut c_void,
    _: u64,
    _: *const c_char,
) -> *const c_char {
    b"\0".as_ptr() as *const c_char
}

#[no_mangle]
pub extern "C" fn SteamAPI_ISteamMatchmaking_SetLobbyData(
    _: *mut c_void,
    _: u64,
    _: *const c_char,
    _: *const c_char,
) -> bool {
    true
}

#[no_mangle]
pub extern "C" fn SteamAPI_ISteamMatchmaking_GetLobbyOwner(_: *mut c_void, _: u64) -> u64 {
    FAKE_STEAM_ID
}

// ==========================================
// ISteamRemoteStorage
// ==========================================

#[no_mangle]
pub extern "C" fn SteamAPI_ISteamRemoteStorage_FileWrite(
    _: *mut c_void,
    _: *const c_char,
    _: *const c_void,
    _: i32,
) -> bool {
    true
}

#[no_mangle]
pub extern "C" fn SteamAPI_ISteamRemoteStorage_FileRead(
    _: *mut c_void,
    _: *const c_char,
    _: *mut c_void,
    _: i32,
) -> i32 {
    0
}

#[no_mangle]
pub extern "C" fn SteamAPI_ISteamRemoteStorage_FileExists(_: *mut c_void, _: *const c_char) -> bool {
    false
}

#[no_mangle]
pub extern "C" fn SteamAPI_ISteamRemoteStorage_GetFileSize(_: *mut c_void, _: *const c_char) -> i32 {
    0
}

#[no_mangle]
pub extern "C" fn SteamAPI_ISteamRemoteStorage_IsCloudEnabledForAccount(_: *mut c_void) -> bool {
    false
}

#[no_mangle]
pub extern "C" fn SteamAPI_ISteamRemoteStorage_IsCloudEnabledForApp(_: *mut c_void) -> bool {
    false
}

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
        log(&format!(
            "DLL loaded. Among Us ShadowCrack v3 OFFLINE (AppID: {}). BLoggedOn=false, auth=disabled.",
            AMONG_US_APPID
        ));
    }
    true
}