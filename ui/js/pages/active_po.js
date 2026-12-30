import { invokeCmd } from '../common/api.js';
import { escapeHtml, formatDateId, formatMeter, formatRupiah } from '../common/format.js';
import { confirmDialog, showToast } from '../common/ui.js';

export async function renderActivePo(root, ctx) {
    const summary = await invokeCmd('get_dashboard_summary');

    if (!summary.has_any_data) {
        root.innerHTML = `
            <div class="card-accent-yellow p-4 p-lg-5 text-center mx-auto my-4 nb-welcome-card">
                <div class="mb-3">
                    <i class="bi bi-scissors fs-1 text-dark" aria-hidden="true"></i>
                </div>
                <h1 class="h3 fw-bold mb-3">Selamat Datang di Denbagus Collection</h1>
                <div class="d-grid gap-3 d-sm-flex justify-content-sm-center">
                    <button type="button" class="btn btn-primary btn-lg px-4" id="welcome-seed-btn">
                        <i class="bi bi-stars" aria-hidden="true"></i>
                        <span>Mulai dengan Data Contoh</span>
                    </button>
                    <button type="button" class="btn btn-light btn-lg px-4" id="welcome-empty-btn">
                        <span>Mulai Kosong</span>
                    </button>
                </div>
            </div>
        `;

        document.getElementById('welcome-seed-btn').addEventListener('click', async () => {
            try {
                await invokeCmd('seed_demo_data');
                showToast('Data contoh berhasil disiapkan');
                await renderActivePo(root, ctx);
            } catch (err) {
                showToast(String(err), 'danger');
            }
        });

        document.getElementById('welcome-empty-btn').addEventListener('click', () => {
            ctx.openNewPoWizard();
        });
        return;
    }

    root.innerHTML = `
        <div class="d-flex flex-column flex-sm-row align-items-sm-center justify-content-between gap-3 mb-3">
            <h1 class="h4 fw-bold mb-0">PO Berjalan</h1>
            <button type="button" class="btn btn-primary" id="active-new-po-btn">
                <i class="bi bi-plus-lg" aria-hidden="true"></i>
                <span>Buat PO Baru</span>
            </button>
        </div>

        <div class="card-solid p-3 mb-3">
            <label for="active-po-search" class="pos-head-mini-label">Cari PO Berjalan</label>
            <input type="search" id="active-po-search" class="form-control" placeholder="Ketik nomor PO atau nama pelanggan">
        </div>

        <div id="active-po-list" class="d-flex flex-column gap-3"></div>
    `;

    const searchInput = document.getElementById('active-po-search');
    const listEl = document.getElementById('active-po-list');

    async function loadList() {
        const rows = await invokeCmd('list_active_orders', { search: searchInput.value || null });
        if (rows.length === 0) {
            listEl.innerHTML = `
                <div class="empty-state-box">
                    <i class="bi bi-clipboard fs-1 d-block mb-2" aria-hidden="true"></i>
                    <div class="fw-bold text-uppercase mb-3">Belum ada PO berjalan</div>
                    <button type="button" class="btn btn-primary" id="empty-create-po-btn">Buat PO Baru</button>
                </div>
            `;
            document.getElementById('empty-create-po-btn')?.addEventListener('click', () => ctx.openNewPoWizard());
            return;
        }

        listEl.innerHTML = rows.map((po) => `
            <div class="card-solid p-3 d-flex flex-column flex-lg-row align-items-lg-center justify-content-between gap-3">
                <div>
                    <div class="d-flex align-items-center gap-2 flex-wrap">
                        <span class="fw-bold fs-5">${escapeHtml(po.po_number)}</span>
                        <span class="badge text-bg-secondary">Berjalan</span>
                        ${po.is_demo ? '<span class="badge badge-demo">Contoh</span>' : ''}
                    </div>
                    <div class="fw-bold mt-1">${escapeHtml(po.customer_name)}</div>
                    <div class="text-secondary small fw-semibold mt-1">
                        Tanggal ${escapeHtml(formatDateId(po.order_date))} | Qty: ${po.total_pcs} pcs | Kain: ${escapeHtml(formatMeter(po.total_meters))}
                    </div>
                </div>
                <div class="d-flex flex-wrap align-items-center gap-2">
                    <div class="nb-amount-text me-2">${escapeHtml(formatRupiah(po.total_amount))}</div>
                    <button type="button" class="btn btn-primary btn-sm" data-continue-po="${po.id}">
                        <span>Lanjutkan</span>
                    </button>
                    <button type="button" class="btn btn-outline-success btn-sm" data-complete-po="${po.id}" data-po-label="${escapeHtml(po.po_number)}" data-pcs="${po.total_pcs}" data-meters="${escapeHtml(formatMeter(po.total_meters))}" data-amount="${escapeHtml(formatRupiah(po.total_amount))}">
                        <i class="bi bi-check-lg" aria-hidden="true"></i>
                        <span>Tandai Selesai</span>
                    </button>
                    <button type="button" class="btn btn-outline-danger btn-sm" data-delete-po="${po.id}" data-po-label="${escapeHtml(po.po_number)}" aria-label="Hapus PO">
                        <i class="bi bi-trash" aria-hidden="true"></i>
                    </button>
                </div>
            </div>
        `).join('');

        listEl.querySelectorAll('[data-continue-po]').forEach((btn) => {
            btn.addEventListener('click', () => ctx.openPoWizard(Number(btn.dataset.continuePo), 1, false));
        });

        listEl.querySelectorAll('[data-complete-po]').forEach((btn) => {
            btn.addEventListener('click', async () => {
                const ok = await confirmDialog({
                    title: 'Tandai PO Selesai',
                    body: `PO ${btn.dataset.poLabel} (Qty: ${btn.dataset.pcs} pcs, Kain: ${btn.dataset.meters}, Amount: ${btn.dataset.amount}) akan dipindahkan ke Riwayat dan dikunci`,
                    confirmText: 'Tandai Selesai',
                    confirmClass: 'btn-success',
                });
                if (!ok) return;
                try {
                    await invokeCmd('mark_order_completed', { orderId: Number(btn.dataset.completePo) });
                    showToast('PO ditandai selesai dan masuk ke Riwayat');
                    await loadList();
                } catch (err) {
                    showToast(String(err), 'danger');
                }
            });
        });

        listEl.querySelectorAll('[data-delete-po]').forEach((btn) => {
            btn.addEventListener('click', async () => {
                const ok = await confirmDialog({
                    title: 'Hapus PO',
                    body: `Hapus PO ${btn.dataset.poLabel} secara permanen`,
                    confirmText: 'Hapus',
                    confirmClass: 'btn-danger',
                });
                if (!ok) return;
                try {
                    await invokeCmd('delete_order', { orderId: Number(btn.dataset.deletePo) });
                    showToast('PO berhasil dihapus');
                    await loadList();
                } catch (err) {
                    showToast(String(err), 'danger');
                }
            });
        });
    }

    document.getElementById('active-new-po-btn').addEventListener('click', () => ctx.openNewPoWizard());
    searchInput.addEventListener('input', () => loadList());

    await loadList();
}
