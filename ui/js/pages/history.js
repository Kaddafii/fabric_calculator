import { invokeCmd } from '../common/api.js';
import { escapeHtml, formatDateId, formatMeter, formatRupiah } from '../common/format.js';
import { confirmDialog, showToast } from '../common/ui.js';

export async function renderHistory(root, ctx) {
    const selectedIds = new Set();

    root.innerHTML = `
        <div class="d-flex flex-column flex-sm-row align-items-sm-center justify-content-between gap-3 mb-3">
            <h1 class="h4 fw-bold mb-0">Riwayat</h1>
            <button type="button" class="btn btn-primary" id="hist-combined-btn" disabled>
                <i class="bi bi-layers" aria-hidden="true"></i>
                <span>Rekap Gabungan (<span id="hist-selected-count">0</span>)</span>
            </button>
        </div>

        <div class="card-solid p-3 mb-3">
            <div class="row g-2">
                <div class="col-12 col-md-6">
                    <label for="hist-search" class="pos-head-mini-label">Cari PO atau Pelanggan</label>
                    <input type="search" id="hist-search" class="form-control" placeholder="Ketik nomor PO atau nama pelanggan">
                </div>
                <div class="col-6 col-md-3">
                    <label for="hist-start" class="pos-head-mini-label">Dari Tanggal</label>
                    <input type="date" id="hist-start" class="form-control">
                </div>
                <div class="col-6 col-md-3">
                    <label for="hist-end" class="pos-head-mini-label">Sampai Tanggal</label>
                    <input type="date" id="hist-end" class="form-control">
                </div>
            </div>
        </div>

        <div id="hist-list" class="d-flex flex-column gap-3"></div>
    `;

    const searchEl = document.getElementById('hist-search');
    const startEl = document.getElementById('hist-start');
    const endEl = document.getElementById('hist-end');
    const listEl = document.getElementById('hist-list');
    const combinedBtn = document.getElementById('hist-combined-btn');
    const countSpan = document.getElementById('hist-selected-count');

    function updateCombinedBtn() {
        countSpan.textContent = String(selectedIds.size);
        combinedBtn.disabled = selectedIds.size === 0;
    }

    async function loadHistory() {
        const rows = await invokeCmd('list_history_orders', {
            filter: {
                search: searchEl.value.trim() || null,
                start_date: startEl.value || null,
                end_date: endEl.value || null,
            },
        });

        if (rows.length === 0) {
            listEl.innerHTML = `
                <div class="empty-state-box">
                    <i class="bi bi-clock-history fs-1 d-block mb-2" aria-hidden="true"></i>
                    <div class="fw-bold text-uppercase">Belum ada PO yang ditandai selesai</div>
                </div>
            `;
            return;
        }

        listEl.innerHTML = rows.map((po) => `
            <div class="card-solid p-3 d-flex flex-column flex-lg-row align-items-lg-center justify-content-between gap-3">
                <div class="d-flex align-items-start gap-3">
                    <input type="checkbox" class="form-check-input mt-1 nb-history-checkbox" data-select-po="${po.id}" ${selectedIds.has(po.id) ? 'checked' : ''} aria-label="Pilih PO ${escapeHtml(po.po_number)}">
                    <div>
                        <div class="d-flex align-items-center gap-2 flex-wrap">
                            <span class="fw-bold fs-5">${escapeHtml(po.po_number)}</span>
                            <span class="badge text-bg-success">Selesai</span>
                            ${po.is_demo ? '<span class="badge badge-demo">Contoh</span>' : ''}
                        </div>
                        <div class="fw-bold mt-1">${escapeHtml(po.customer_name)}</div>
                        <div class="text-secondary small fw-semibold mt-1">
                            Tanggal ${escapeHtml(formatDateId(po.order_date))} | Qty: ${po.total_pcs} pcs | Kain: ${escapeHtml(formatMeter(po.total_meters))}
                        </div>
                    </div>
                </div>
                <div class="d-flex flex-wrap align-items-center gap-2">
                    <div class="nb-amount-text me-2">${escapeHtml(formatRupiah(po.total_amount))}</div>
                    <button type="button" class="btn btn-primary btn-sm" data-view-po="${po.id}">Lihat</button>
                    <button type="button" class="btn btn-light btn-sm" data-dup-po="${po.id}">Duplikat</button>
                    <button type="button" class="btn btn-outline-primary btn-sm" data-reopen-po="${po.id}" data-po-label="${escapeHtml(po.po_number)}">Buka Kembali</button>
                </div>
            </div>
        `).join('');

        listEl.querySelectorAll('[data-select-po]').forEach((cb) => {
            cb.addEventListener('change', () => {
                const id = Number(cb.dataset.selectPo);
                if (cb.checked) selectedIds.add(id);
                else selectedIds.delete(id);
                updateCombinedBtn();
            });
        });

        listEl.querySelectorAll('[data-view-po]').forEach((btn) => {
            btn.addEventListener('click', () => ctx.openPoWizard(Number(btn.dataset.viewPo), 3, true));
        });

        listEl.querySelectorAll('[data-dup-po]').forEach((btn) => {
            btn.addEventListener('click', async () => {
                try {
                    const newPo = await invokeCmd('duplicate_order', { orderId: Number(btn.dataset.dupPo) });
                    showToast(`PO diduplikat menjadi ${newPo.order.po_number}`);
                    ctx.openPoWizard(newPo.order.id, 2);
                } catch (err) {
                    showToast(String(err), 'danger');
                }
            });
        });

        listEl.querySelectorAll('[data-reopen-po]').forEach((btn) => {
            btn.addEventListener('click', async () => {
                const ok = await confirmDialog({
                    title: 'Buka Kembali PO',
                    body: `PO ${btn.dataset.poLabel} akan dibuka kembali dan dipindahkan ke PO Berjalan agar dapat diedit`,
                    confirmText: 'Buka Kembali',
                    confirmClass: 'btn-primary',
                });
                if (!ok) return;
                try {
                    const poId = Number(btn.dataset.reopenPo);
                    await invokeCmd('reopen_order', { orderId: poId });
                    showToast('PO dibuka kembali di PO Berjalan');
                    ctx.openPoWizard(poId, 2);
                } catch (err) {
                    showToast(String(err), 'danger');
                }
            });
        });
    }

    combinedBtn.addEventListener('click', async () => {
        const orderIds = Array.from(selectedIds);
        const report = await invokeCmd('get_combined_fabric_recap', { orderIds });
        const modalRoot = document.getElementById('modal-root');
        modalRoot.innerHTML = `
            <div class="modal fade" id="combinedRecapModal" tabindex="-1" aria-hidden="true">
                <div class="modal-dialog modal-lg modal-dialog-scrollable">
                    <div class="modal-content">
                        <div class="modal-header">
                            <h5 class="modal-title fw-bold">Rekap Kebutuhan Kain Gabungan</h5>
                            <button type="button" class="btn-close" data-bs-dismiss="modal" aria-label="Tutup"></button>
                        </div>
                        <div class="modal-body">
                            <div class="mb-3 small fw-bold">
                                ${report.orders.length} PO | Qty: ${report.grand_total_pcs} pcs | Kain: ${escapeHtml(formatMeter(report.grand_total_meters))} | Amount: ${escapeHtml(formatRupiah(report.grand_total_material_cost))}
                            </div>
                            <div class="table-responsive">
                                <table class="table table-sm mb-0">
                                    <thead>
                                        <tr>
                                            <th>Bahan Kain</th>
                                            <th>Warna</th>
                                            <th>Qty</th>
                                            <th>Kebutuhan</th>
                                            <th>Amount</th>
                                        </tr>
                                    </thead>
                                    <tbody>
                                        ${report.lines.map((l) => `
                                            <tr>
                                                <td class="fw-semibold">${escapeHtml(l.material_name)}</td>
                                                <td>${escapeHtml(l.color)}</td>
                                                <td>${l.total_pcs}</td>
                                                <td class="fw-bold">${escapeHtml(formatMeter(l.total_meters))}</td>
                                                <td>${escapeHtml(formatRupiah(l.total_material_cost))}</td>
                                            </tr>
                                        `).join('')}
                                    </tbody>
                                </table>
                            </div>
                        </div>
                        <div class="modal-footer">
                            <button type="button" class="btn btn-light" data-bs-dismiss="modal">Tutup</button>
                            <button type="button" class="btn btn-success" id="combined-export-btn">Unduh Excel</button>
                        </div>
                    </div>
                </div>
            </div>
        `;
        const modal = new bootstrap.Modal(document.getElementById('combinedRecapModal'));
        document.getElementById('combined-export-btn').addEventListener('click', async () => {
            try {
                const path = await invokeCmd('export_combined_recap_excel_dialog', { orderIds });
                if (path) showToast('Rekap gabungan disimpan ke Excel');
            } catch (err) {
                showToast(String(err), 'danger');
            }
        });
        modal.show();
    });

    searchEl.addEventListener('input', loadHistory);
    startEl.addEventListener('change', loadHistory);
    endEl.addEventListener('change', loadHistory);

    await loadHistory();
}
