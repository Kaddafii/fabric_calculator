import { invokeCmd } from '../common/api.js';
import { escapeHtml } from '../common/format.js';
import { confirmDialog, showToast } from '../common/ui.js';

export async function renderSettings(root, ctx) {
    const [settings, summary] = await Promise.all([
        invokeCmd('get_settings'),
        invokeCmd('get_dashboard_summary'),
    ]);

    root.innerHTML = `
        <div class="mb-3">
            <h1 class="h4 fw-bold mb-0">Pengaturan</h1>
        </div>

        <div class="row g-3">
            <div class="col-12 col-lg-6">
                <div class="card-solid p-3 p-lg-4 h-100">
                    <h2 class="h6 fw-bold mb-3">Profil & Cadangan Otomatis</h2>
                    <form id="settings-form" class="d-flex flex-column gap-3">
                        <div>
                            <label for="set-biz-name" class="pos-head-mini-label">Nama Usaha</label>
                            <input type="text" id="set-biz-name" class="form-control" value="${escapeHtml(settings.business_name)}" required>
                        </div>
                        <div>
                            <label for="set-backup-dir" class="pos-head-mini-label">Folder Cadangan Otomatis</label>
                            <div class="d-flex gap-2">
                                <input type="text" id="set-backup-dir" class="form-control" value="${escapeHtml(settings.backup_dir)}">
                                <button type="button" class="btn btn-light flex-shrink-0" id="btn-pick-folder">Pilih Folder</button>
                            </div>
                        </div>
                        <button type="submit" class="btn btn-primary">Simpan Pengaturan</button>
                    </form>
                </div>
            </div>

            <div class="col-12 col-lg-6">
                <div class="card-solid p-3 p-lg-4 mb-3">
                    <h2 class="h6 fw-bold mb-3">Cadangan & Pulihkan Data</h2>
                    <div class="d-flex flex-wrap gap-2">
                        <button type="button" class="btn btn-primary" id="btn-backup-now">Cadangkan Sekarang</button>
                        <button type="button" class="btn btn-light" id="btn-export-backup">Ekspor File</button>
                        <button type="button" class="btn btn-outline-danger" id="btn-import-backup">Pulihkan File</button>
                    </div>
                </div>

                <div class="card-solid p-3 p-lg-4">
                    <h2 class="h6 fw-bold mb-3">Data Contoh</h2>
                    <div class="d-flex flex-wrap gap-2">
                        <button type="button" class="btn btn-light" id="btn-demo-seed" ${summary.has_demo_data ? 'disabled' : ''}>Isi Data Contoh</button>
                        <button type="button" class="btn btn-light" id="btn-demo-reset">Atur Ulang</button>
                        <button type="button" class="btn btn-outline-danger" id="btn-demo-clear" ${!summary.has_demo_data ? 'disabled' : ''}>Hapus Data Contoh</button>
                    </div>
                </div>
            </div>
        </div>
    `;

    document.getElementById('btn-pick-folder').addEventListener('click', async () => {
        try {
            const folder = await invokeCmd('pick_folder_dialog');
            if (folder) {
                document.getElementById('set-backup-dir').value = folder;
            }
        } catch (err) {
            showToast(String(err), 'danger');
        }
    });

    document.getElementById('settings-form').addEventListener('submit', async (e) => {
        e.preventDefault();
        try {
            const updated = await invokeCmd('save_settings', {
                businessName: document.getElementById('set-biz-name').value.trim(),
                backupDir: document.getElementById('set-backup-dir').value.trim(),
            });
            document.getElementById('sidebar-business-name').textContent = updated.business_name;
            showToast('Pengaturan disimpan');
        } catch (err) {
            showToast(String(err), 'danger');
        }
    });

    document.getElementById('btn-backup-now').addEventListener('click', async () => {
        try {
            await invokeCmd('backup_now');
            showToast('Cadangan berhasil dibuat');
        } catch (err) {
            showToast(String(err), 'danger');
        }
    });

    document.getElementById('btn-export-backup').addEventListener('click', async () => {
        try {
            const path = await invokeCmd('export_backup_dialog');
            if (path) showToast('File cadangan berhasil diekspor');
        } catch (err) {
            showToast(String(err), 'danger');
        }
    });

    document.getElementById('btn-import-backup').addEventListener('click', async () => {
        const ok = await confirmDialog({
            title: 'Pulihkan Cadangan',
            body: 'Data yang ada saat ini akan diganti dengan isi file cadangan yang dipilih',
            confirmText: 'Pulihkan',
            confirmClass: 'btn-danger',
        });
        if (!ok) return;
        try {
            const done = await invokeCmd('import_backup_dialog');
            if (done) {
                showToast('Data berhasil dipulihkan');
                ctx.navigate('active_po');
            }
        } catch (err) {
            showToast(String(err), 'danger');
        }
    });

    document.getElementById('btn-demo-seed').addEventListener('click', async () => {
        const ok = await confirmDialog({
            title: 'Isi Data Contoh',
            body: 'Tambahkan bahan kain, komponen biaya, model baju, dan contoh PO untuk demo',
            confirmText: 'Isi Data Contoh',
        });
        if (!ok) return;
        try {
            await invokeCmd('seed_demo_data');
            showToast('Data contoh ditambahkan');
            await renderSettings(root, ctx);
        } catch (err) {
            showToast(String(err), 'danger');
        }
    });

    document.getElementById('btn-demo-reset').addEventListener('click', async () => {
        const ok = await confirmDialog({
            title: 'Atur Ulang Data Contoh',
            body: 'Data contoh akan dikembalikan ke kondisi awal tanpa menghapus data asli',
            confirmText: 'Atur Ulang',
        });
        if (!ok) return;
        try {
            await invokeCmd('reset_demo_data');
            showToast('Data contoh diatur ulang');
            await renderSettings(root, ctx);
        } catch (err) {
            showToast(String(err), 'danger');
        }
    });

    document.getElementById('btn-demo-clear').addEventListener('click', async () => {
        const ok = await confirmDialog({
            title: 'Hapus Data Contoh',
            body: 'Hanya data contoh yang akan dihapus, data asli yang Anda buat tetap aman',
            confirmText: 'Hapus Data Contoh',
            confirmClass: 'btn-danger',
        });
        if (!ok) return;
        try {
            await invokeCmd('clear_demo_data');
            showToast('Data contoh berhasil dihapus');
            await renderSettings(root, ctx);
        } catch (err) {
            showToast(String(err), 'danger');
        }
    });
}
