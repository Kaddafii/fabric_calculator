export async function invokeCmd(cmd, args = {}) {
    if (!window.__TAURI__?.core?.invoke) {
        throw new Error('Aplikasi desktop belum siap');
    }
    return window.__TAURI__.core.invoke(cmd, args);
}
