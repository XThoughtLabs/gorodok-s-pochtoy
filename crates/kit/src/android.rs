//! Обход ограничений движка на Android: чтение файлов из APK и папка программы.
//!
//! Движок читает файл из APK в память и никогда её не освобождает (раздел 14
//! архитектуры). Здесь файл читается сразу в свой буфер, поэтому утечки нет.
//! Кнопки громкости возвращает системе добавка `java/MainActivityInject.java`.

use macroquad::miniquad::native::android::{attach_jni_env, ndk_sys, ACTIVITY};
use std::ffi::{c_char, c_int, CStr, CString};
use std::path::PathBuf;

// В `ndk_sys` этой функции нет для части процессоров.
extern "C" {
    fn AAssetManager_fromJava(
        env: *mut ndk_sys::JNIEnv,
        manager: ndk_sys::jobject,
    ) -> *mut ndk_sys::AAssetManager;
}

/// Вызывает метод без параметров, который возвращает объект. Пустой ответ и ошибка
/// Java дают `None`.
///
/// # Safety
/// `env` получен для этого потока, `object` это живой объект Java.
unsafe fn call(
    env: *mut ndk_sys::JNIEnv,
    object: ndk_sys::jobject,
    name: &CStr,
    signature: &CStr,
) -> Option<ndk_sys::jobject> {
    let jni = &**env;
    let class = jni.GetObjectClass?(env, object);
    let method = jni.GetMethodID?(env, class, name.as_ptr(), signature.as_ptr());
    let answer = if method.is_null() {
        std::ptr::null_mut()
    } else {
        jni.CallObjectMethod?(env, object, method)
    };
    jni.DeleteLocalRef?(env, class);
    if jni.ExceptionCheck?(env) != 0 {
        jni.ExceptionClear?(env);
        return None;
    }
    (!answer.is_null()).then_some(answer)
}

extern "C" {
    fn _exit(code: std::ffi::c_int) -> !;
}

/// Закрывает игру: выход, который выбрал взрослый. Функция выхода движка на Android ничего
/// не делает.
///
/// Вместе с окном кончается и вся программа: иначе игра, которую тут же открыли снова,
/// получила бы запоздалое сообщение о закрытии прежнего окна.
pub fn finish() -> ! {
    close_window();
    // SAFETY: сохранение и журнал уже записаны, другие потоки больше не нужны. Обычный
    // `exit` ждал бы их и мог упасть.
    unsafe { _exit(0) }
}

fn close_window() {
    // SAFETY: как в `read_asset`; `finish` можно звать из любого потока.
    unsafe {
        let env = attach_jni_env();
        let jni = &**env;
        let (Some(class_of), Some(method_of), Some(run)) =
            (jni.GetObjectClass, jni.GetMethodID, jni.CallVoidMethod)
        else {
            return;
        };
        let class = class_of(env, ACTIVITY);
        let method = method_of(env, class, c"finish".as_ptr(), c"()V".as_ptr());
        if !method.is_null() {
            run(env, ACTIVITY, method);
        }
        if let (Some(check), Some(clear)) = (jni.ExceptionCheck, jni.ExceptionClear) {
            if check(env) != 0 {
                clear(env);
            }
        }
        if let Some(delete) = jni.DeleteLocalRef {
            delete(env, class);
        }
    }
}

/// Читает файл из APK целиком.
pub fn read_asset(path: &str) -> Result<Vec<u8>, String> {
    let name = CString::new(path).map_err(|_| "негодное имя".to_string())?;
    // SAFETY: поток игры прикреплён к Java на всё время работы, окно живо, пока идёт
    // поток. Каждый открытый файл закрывается, длина буфера равна длине файла.
    unsafe {
        let env = attach_jni_env();
        let activity = ACTIVITY;
        let java = call(
            env,
            activity,
            c"getAssets",
            c"()Landroid/content/res/AssetManager;",
        )
        .ok_or("нет доступа к файлам игры")?;
        let manager = AAssetManager_fromJava(env, java);
        let asset = ndk_sys::AAssetManager_open(
            manager,
            name.as_ptr(),
            ndk_sys::AASSET_MODE_STREAMING as c_int,
        );
        let result = if asset.is_null() {
            Err("файла нет".to_string())
        } else {
            let result = read_all(asset);
            ndk_sys::AAsset_close(asset);
            result
        };
        if let Some(delete) = (**env).DeleteLocalRef {
            delete(env, java);
        }
        result
    }
}

/// # Safety
/// `asset` открыт и не закрыт.
unsafe fn read_all(asset: *mut ndk_sys::AAsset) -> Result<Vec<u8>, String> {
    let length = usize::try_from(ndk_sys::AAsset_getLength64(asset))
        .map_err(|_| "неизвестная длина".to_string())?;
    let mut bytes = vec![0u8; length];
    let mut done = 0;
    while done < length {
        let left = &mut bytes[done..];
        let n = ndk_sys::AAsset_read(asset, left.as_mut_ptr().cast(), left.len() as _);
        match usize::try_from(n) {
            Ok(n) if n > 0 => done += n,
            _ => return Err(format!("прочитано {done} из {length}")),
        }
    }
    Ok(bytes)
}

/// Личная папка программы у того пользователя планшета, который её запустил.
pub fn files_dir() -> Option<PathBuf> {
    // SAFETY: как в `read_asset`; текст строки копируется до её освобождения.
    unsafe {
        let env = attach_jni_env();
        let activity = ACTIVITY;
        let folder = call(env, activity, c"getFilesDir", c"()Ljava/io/File;")?;
        let text = call(env, folder, c"getAbsolutePath", c"()Ljava/lang/String;");
        let jni = &**env;
        jni.DeleteLocalRef?(env, folder);
        let text = text?;
        let chars: *const c_char = jni.GetStringUTFChars?(env, text, std::ptr::null_mut());
        let path = (!chars.is_null()).then(|| {
            let path = CStr::from_ptr(chars).to_string_lossy().into_owned();
            PathBuf::from(path)
        });
        if !chars.is_null() {
            jni.ReleaseStringUTFChars?(env, text, chars);
        }
        jni.DeleteLocalRef?(env, text);
        path
    }
}
