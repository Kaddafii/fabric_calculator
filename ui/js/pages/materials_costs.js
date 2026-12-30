import { invokeCmd } from '../common/api.js';
import {
    attachMoneyAutoFormat,
    escapeHtml,
    formatDecimalInput,
    formatMoneyInput,
    formatMoneyLive,
    formatRupiah,
} from '../common/format.js';
import { confirmDialog, showToast } from '../common/ui.js';

export async function renderMaterialsCosts(root) {
    let materialsMap = new Map();
    let costsMap = new Map();

    root.innerHTML = `
        <div class="mb-3">
            <h1 class="h4 fw-bold mb-0">Bahan & Biaya</h1>
        </div>

        <ul class="nav nav-pills gap-2 mb-3" role="tablist">
            <li class="nav-item" role="presentation">
                <button class="nav-link active" data-bs-toggle="pill" data-bs-target="#pane-materials" type="button" role="tab">Bahan Kain</button>
            </li>
            <li class="nav-item" role="presentation">
                <button class="nav-link" data-bs-toggle="pill" data-bs-target="#pane-costs" type="button" role="tab">Komponen Biaya</button>
            </li>
        </ul>

        <div class="tab-content">
            <div class="tab-pane fade show active" id="pane-materials" role="tabpanel">
                <div class="d-flex justify-content-between align-items-center mb-3 gap-2 flex-wrap">
                    <input type="search" id="mat-search" class="form-control nb-search-narrow" placeholder="Cari nama bahan">
                    <button type="button" class="btn btn-primary" id="mat-add-btn">Tambah Bahan</button>
                </div>
                <div id="mat-list" class="d-flex flex-column gap-2"></div>
            </div>

            <div class="tab-pane fade" id="pane-costs" role="tabpanel">
                <div class="d-flex justify-content-end mb-3">
                    <button type="button" class="btn btn-primary" id="cost-add-btn">Tambah Komponen Biaya</button>
                </div>
                <div id="cost-list" class="d-flex flex-column gap-2"></div>
            </div>
        </div>
    `;

    const matSearchEl = document.getElementById('mat-search');
    const matListEl = document.getElementById('mat-list');
    const costListEl = document.getElementById('cost-list');

    async function loadMaterials() {
        const rows = await invokeCmd('list_materials', { search: matSearchEl.value.trim() || null });
        materialsMap = new Map(rows.map((m) => [m.id, m]));
        if (rows.length === 0) {
            matListEl.innerHTML = `
                <div class="empty-state-box">
                    <i class="bi bi-box-seam fs-1 d-block mb-2" aria-hidden="true"></i>
                    <div class="fw-bold text-uppercase mb-3">Belum ada bahan kain</div>
                    <button type="button" class="btn btn-primary" id="empty-add-mat">Tambah Bahan</button>
                </div>
            `;
            document.getElementById('empty-add-mat')?.addEventListener('click', () => openMaterialModal(null, loadMaterials));
            return;
        }
        matListEl.innerHTML = `<div class="card-solid p-3">${rows.map((m) => `
            <div class="nb-row-divider d-flex flex-column flex-sm-row align-items-sm-center justify-content-between gap-2">
                <div>
                    <div class="d-flex align-items-center gap-2 flex-wrap">
                        <span class="fw-bold">${escapeHtml(m.name)}</span>
                        ${m.is_demo ? '<span class="badge badge-demo">Contoh</span>' : ''}
                    </div>
                    <div class="small fw-semibold text-secondary">Price: ${escapeHtml(formatRupiah(m.price_per_meter))} / ${escapeHtml(m.unit)}</div>
                </div>
                <div class="d-flex gap-2">
                    <button type="button" class="btn btn-light btn-sm" data-edit-mat-id="${m.id}">Ubah</button>
                    <button type="button" class="btn btn-outline-danger btn-sm" data-del-mat="${m.id}" data-mat-name="${escapeHtml(m.name)}" aria-label="Hapus bahan">
                        <i class="bi bi-trash" aria-hidden="true"></i>
                    </button>
                </div>
            </div>
        `).join('')}</div>`;

        matListEl.querySelectorAll('[data-edit-mat-id]').forEach((btn) => {
            btn.addEventListener('click', () => {
                const mat = materialsMap.get(Number(btn.dataset.editMatId));
                if (mat) openMaterialModal(mat, loadMaterials);
            });
        });
        matListEl.querySelectorAll('[data-del-mat]').forEach((btn) => {
            btn.addEventListener('click', async () => {
                const ok = await confirmDialog({
                    title: 'Hapus Bahan Kain',
                    body: `Hapus bahan ${btn.dataset.matName}`,
                    confirmText: 'Hapus',
                    confirmClass: 'btn-danger',
                });
                if (!ok) return;
                try {
                    await invokeCmd('delete_material', { id: Number(btn.dataset.delMat) });
                    showToast('Bahan kain dihapus');
                    await loadMaterials();
                } catch (err) {
                    showToast(String(err), 'danger');
                }
            });
        });
    }

    async function loadCosts() {
        const rows = await invokeCmd('list_cost_components');
        costsMap = new Map(rows.map((c) => [c.id, c]));
        if (rows.length === 0) {
            costListEl.innerHTML = `
                <div class="empty-state-box">
                    <i class="bi bi-cash-stack fs-1 d-block mb-2" aria-hidden="true"></i>
                    <div class="fw-bold text-uppercase mb-3">Belum ada komponen biaya</div>
                    <button type="button" class="btn btn-primary" id="empty-add-cost">Tambah Komponen Biaya</button>
                </div>
            `;
            document.getElementById('empty-add-cost')?.addEventListener('click', () => openCostModal(null, loadCosts));
            return;
        }
        const typeLabel = { per_pcs: 'Per Pcs', per_unit: 'Per Unit', percentage: 'Persentase' };
        costListEl.innerHTML = `<div class="card-solid p-3">${rows.map((c) => `
            <div class="nb-row-divider d-flex flex-column flex-sm-row align-items-sm-center justify-content-between gap-2">
                <div>
                    <div class="d-flex align-items-center gap-2 flex-wrap">
                        <span class="fw-bold">${escapeHtml(c.name)}</span>
                        <span class="badge text-bg-light">${typeLabel[c.calculation_type] || c.calculation_type}</span>
                        ${c.is_demo ? '<span class="badge badge-demo">Contoh</span>' : ''}
                    </div>
                    <div class="small fw-semibold text-secondary">
                        Price: ${c.calculation_type === 'percentage' ? `${escapeHtml(formatDecimalInput(c.default_value))}%` : escapeHtml(formatRupiah(c.default_value))}
                    </div>
                </div>
                <div class="d-flex gap-2">
                    <button type="button" class="btn btn-light btn-sm" data-edit-cost-id="${c.id}">Ubah</button>
                    <button type="button" class="btn btn-outline-danger btn-sm" data-del-cost="${c.id}" data-cost-name="${escapeHtml(c.name)}" aria-label="Hapus komponen biaya">
                        <i class="bi bi-trash" aria-hidden="true"></i>
                    </button>
                </div>
            </div>
        `).join('')}</div>`;

        costListEl.querySelectorAll('[data-edit-cost-id]').forEach((btn) => {
            btn.addEventListener('click', () => {
                const cost = costsMap.get(Number(btn.dataset.editCostId));
                if (cost) openCostModal(cost, loadCosts);
            });
        });
        costListEl.querySelectorAll('[data-del-cost]').forEach((btn) => {
            btn.addEventListener('click', async () => {
                const ok = await confirmDialog({
                    title: 'Hapus Komponen Biaya',
                    body: `Hapus komponen ${btn.dataset.costName}`,
                    confirmText: 'Hapus',
                    confirmClass: 'btn-danger',
                });
                if (!ok) return;
                try {
                    await invokeCmd('delete_cost_component', { id: Number(btn.dataset.delCost) });
                    showToast('Komponen biaya dihapus');
                    await loadCosts();
                } catch (err) {
                    showToast(String(err), 'danger');
                }
            });
        });
    }

    document.getElementById('mat-add-btn').addEventListener('click', () => openMaterialModal(null, loadMaterials));
    document.getElementById('cost-add-btn').addEventListener('click', () => openCostModal(null, loadCosts));
    matSearchEl.addEventListener('input', loadMaterials);

    await Promise.all([loadMaterials(), loadCosts()]);
}

function openMaterialModal(existing, onSaved) {
    const modalRoot = document.getElementById('modal-root');
    modalRoot.innerHTML = `
        <div class="modal fade" id="matModal" tabindex="-1" aria-hidden="true">
            <div class="modal-dialog modal-dialog-centered">
                <form id="mat-form" class="modal-content">
                    <div class="modal-header">
                        <h5 class="modal-title fw-bold">${existing ? 'Ubah Bahan Kain' : 'Tambah Bahan Kain'}</h5>
                        <button type="button" class="btn-close" data-bs-dismiss="modal" aria-label="Tutup"></button>
                    </div>
                    <div class="modal-body d-flex flex-column gap-3">
                        <div>
                            <label for="m-name" class="pos-head-mini-label">Nama Bahan</label>
                            <input type="text" id="m-name" class="form-control" value="${escapeHtml(existing?.name || '')}" required>
                        </div>
                        <div class="row g-2">
                            <div class="col-8">
                                <label for="m-price" class="pos-head-mini-label">Price per Satuan (Rp.)</label>
                                <input type="text" id="m-price" class="form-control" inputmode="decimal" value="${escapeHtml(existing ? formatMoneyInput(existing.price_per_meter) : '')}" required>
                            </div>
                            <div class="col-4">
                                <label for="m-unit" class="pos-head-mini-label">Satuan</label>
                                <input type="text" id="m-unit" class="form-control" value="${escapeHtml(existing?.unit || 'm')}">
                            </div>
                        </div>
                    </div>
                    <div class="modal-footer">
                        <button type="button" class="btn btn-light" data-bs-dismiss="modal">Batal</button>
                        <button type="submit" class="btn btn-primary">Simpan</button>
                    </div>
                </form>
            </div>
        </div>
    `;
    attachMoneyAutoFormat(document.getElementById('m-price'));
    const modal = new bootstrap.Modal(document.getElementById('matModal'));
    document.getElementById('mat-form').addEventListener('submit', async (e) => {
        e.preventDefault();
        const input = {
            name: document.getElementById('m-name').value.trim(),
            price_per_meter: document.getElementById('m-price').value.trim(),
            unit: document.getElementById('m-unit').value.trim() || 'm',
        };
        try {
            if (existing) {
                await invokeCmd('update_material', { id: existing.id, input });
                showToast('Bahan kain diperbarui');
            } else {
                await invokeCmd('create_material', { input });
                showToast('Bahan kain ditambahkan');
            }
            modal.hide();
            await onSaved();
        } catch (err) {
            showToast(String(err), 'danger');
        }
    });
    modal.show();
}

function openCostModal(existing, onSaved) {
    const modalRoot = document.getElementById('modal-root');
    modalRoot.innerHTML = `
        <div class="modal fade" id="costModal" tabindex="-1" aria-hidden="true">
            <div class="modal-dialog modal-dialog-centered">
                <form id="cost-form" class="modal-content">
                    <div class="modal-header">
                        <h5 class="modal-title fw-bold">${existing ? 'Ubah Komponen Biaya' : 'Tambah Komponen Biaya'}</h5>
                        <button type="button" class="btn-close" data-bs-dismiss="modal" aria-label="Tutup"></button>
                    </div>
                    <div class="modal-body d-flex flex-column gap-3">
                        <div>
                            <label for="c-name" class="pos-head-mini-label">Nama Komponen</label>
                            <input type="text" id="c-name" class="form-control" value="${escapeHtml(existing?.name || '')}" required>
                        </div>
                        <div>
                            <label for="c-type" class="pos-head-mini-label">Cara Hitung</label>
                            <select id="c-type" class="form-select">
                                <option value="per_pcs" ${existing?.calculation_type === 'per_pcs' ? 'selected' : ''}>Per Pcs (Rp.)</option>
                                <option value="per_unit" ${existing?.calculation_type === 'per_unit' ? 'selected' : ''}>Per Unit (Price x Qty)</option>
                                <option value="percentage" ${existing?.calculation_type === 'percentage' ? 'selected' : ''}>Persentase (%)</option>
                            </select>
                        </div>
                        <div class="row g-2">
                            <div class="col-6">
                                <label for="c-val" class="pos-head-mini-label" id="c-val-label">Price Bawaan</label>
                                <input type="text" id="c-val" class="form-control" inputmode="decimal" value="${escapeHtml(existing ? (existing.calculation_type === 'percentage' ? formatDecimalInput(existing.default_value) : formatMoneyInput(existing.default_value)) : '')}" required>
                            </div>
                            <div class="col-6">
                                <label for="c-qty" class="pos-head-mini-label">Qty Bawaan</label>
                                <input type="text" id="c-qty" class="form-control" inputmode="decimal" value="${escapeHtml(existing ? formatDecimalInput(existing.default_quantity) : '1')}">
                            </div>
                        </div>
                        <div class="form-check">
                            <input class="form-check-input" type="checkbox" id="c-show" ${existing?.show_in_customer_detail !== false ? 'checked' : ''}>
                            <label class="form-check-label small fw-semibold" for="c-show">Tampilkan di rincian biaya PDF pelanggan</label>
                        </div>
                    </div>
                    <div class="modal-footer">
                        <button type="button" class="btn btn-light" data-bs-dismiss="modal">Batal</button>
                        <button type="submit" class="btn btn-primary">Simpan</button>
                    </div>
                </form>
            </div>
        </div>
    `;
    const cTypeEl = document.getElementById('c-type');
    const cValEl = document.getElementById('c-val');
    cValEl.addEventListener('input', () => {
        if (cTypeEl.value !== 'percentage') {
            const formatted = formatMoneyLive(cValEl.value);
            if (cValEl.value !== formatted) cValEl.value = formatted;
        }
    });
    const modal = new bootstrap.Modal(document.getElementById('costModal'));
    document.getElementById('cost-form').addEventListener('submit', async (e) => {
        e.preventDefault();
        const input = {
            name: document.getElementById('c-name').value.trim(),
            calculation_type: document.getElementById('c-type').value,
            default_value: document.getElementById('c-val').value.trim(),
            default_quantity: document.getElementById('c-qty').value.trim() || '1',
            show_in_customer_detail: document.getElementById('c-show').checked,
            sort_order: existing?.sort_order ?? 0,
        };
        try {
            if (existing) {
                await invokeCmd('update_cost_component', { id: existing.id, input });
                showToast('Komponen biaya diperbarui');
            } else {
                await invokeCmd('create_cost_component', { input });
                showToast('Komponen biaya ditambahkan');
            }
            modal.hide();
            await onSaved();
        } catch (err) {
            showToast(String(err), 'danger');
        }
    });
    modal.show();
}
