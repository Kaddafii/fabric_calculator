import { invokeCmd } from '../common/api.js';
import {
    attachMoneyAutoFormat,
    escapeHtml,
    formatDecimalInput,
    formatMoneyInput,
    formatRupiah,
} from '../common/format.js';
import { confirmDialog, showToast } from '../common/ui.js';

export async function renderModels(root) {
    let selectedCategory = '';

    root.innerHTML = `
        <div class="d-flex flex-column flex-sm-row align-items-sm-center justify-content-between gap-3 mb-3">
            <h1 class="h4 fw-bold mb-0">Model Baju</h1>
            <button type="button" class="btn btn-primary" id="models-add-btn">
                <i class="bi bi-plus-circle" aria-hidden="true"></i>
                <span>Tambah Model</span>
            </button>
        </div>

        <div class="card-solid p-3 mb-3">
            <div class="row g-2 align-items-end mb-2">
                <div class="col-12 col-md-8">
                    <label for="models-search" class="pos-head-mini-label">Cari Model Baju</label>
                    <input type="search" id="models-search" class="form-control" placeholder="Ketik kode atau nama model">
                </div>
                <div class="col-12 col-md-4">
                    <label for="models-cat-filter" class="pos-head-mini-label">Filter Kategori</label>
                    <select id="models-cat-filter" class="form-select">
                        <option value="">Semua Kategori</option>
                    </select>
                </div>
            </div>
            <div id="models-cat-buttons" class="nb-cat-filter-row"></div>
        </div>

        <div id="models-list" class="row g-3"></div>
    `;

    const searchEl = document.getElementById('models-search');
    const catSelectEl = document.getElementById('models-cat-filter');
    const catBtnsEl = document.getElementById('models-cat-buttons');
    const listEl = document.getElementById('models-list');

    async function loadModels() {
        const allRows = await invokeCmd('list_models', { search: searchEl.value.trim() || null });
        const categories = Array.from(
            new Set(allRows.map((m) => (m.category || 'Umum').trim()).filter(Boolean))
        ).sort((a, b) => a.localeCompare(b, 'id'));

        if (selectedCategory && !categories.includes(selectedCategory)) {
            selectedCategory = '';
        }

        catSelectEl.innerHTML = '<option value="">Semua Kategori</option>' +
            categories.map((cat) => `<option value="${escapeHtml(cat)}" ${cat === selectedCategory ? 'selected' : ''}>${escapeHtml(cat)}</option>`).join('');

        catBtnsEl.innerHTML = [
            `<button type="button" class="nb-cat-btn ${selectedCategory === '' ? 'active' : ''}" data-cat-btn="">Semua</button>`,
            ...categories.map((cat) => `<button type="button" class="nb-cat-btn ${selectedCategory === cat ? 'active' : ''}" data-cat-btn="${escapeHtml(cat)}">${escapeHtml(cat)}</button>`),
        ].join('');

        catBtnsEl.querySelectorAll('[data-cat-btn]').forEach((btn) => {
            btn.addEventListener('click', () => {
                selectedCategory = btn.dataset.catBtn;
                loadModels();
            });
        });

        const rows = selectedCategory
            ? allRows.filter((m) => (m.category || 'Umum').trim() === selectedCategory)
            : allRows;

        if (rows.length === 0) {
            listEl.innerHTML = `
                <div class="col-12">
                    <div class="empty-state-box">Belum ada model baju yang sesuai filter</div>
                </div>
            `;
            return;
        }

        listEl.innerHTML = rows.map((m) => `
            <div class="col-12 col-md-6 col-xl-4">
                <div class="card-solid p-3 h-100 d-flex flex-column justify-content-between gap-3">
                    <div>
                        <div class="d-flex justify-content-between align-items-start gap-2">
                            <span class="badge text-bg-light">${escapeHtml(m.code)}</span>
                            ${m.is_demo ? '<span class="badge badge-demo">Contoh</span>' : ''}
                        </div>
                        <h2 class="h6 fw-bold mt-2 mb-1">${escapeHtml(m.name)}</h2>
                        <div class="small text-secondary">${escapeHtml(m.category)} | ${m.material_count} bahan (${escapeHtml(m.primary_material_name || '')})</div>
                        <div class="nb-amount-pill d-inline-block mt-2">Price: ${escapeHtml(formatRupiah(m.effective_price))}</div>
                    </div>
                    <div class="d-flex gap-2 pt-2 border-top border-dark">
                        <button type="button" class="btn btn-outline-primary btn-sm flex-grow-1" data-edit-model="${m.id}">Ubah</button>
                        <button type="button" class="btn btn-outline-secondary btn-sm" data-dup-model="${m.id}">Duplikat</button>
                        <button type="button" class="btn btn-outline-danger btn-sm" data-del-model="${m.id}" data-model-name="${escapeHtml(m.name)}" aria-label="Hapus model">
                            <i class="bi bi-trash" aria-hidden="true"></i>
                        </button>
                    </div>
                </div>
            </div>
        `).join('');

        listEl.querySelectorAll('[data-edit-model]').forEach((btn) => {
            btn.addEventListener('click', () => openModelFormModal(Number(btn.dataset.editModel), loadModels));
        });

        listEl.querySelectorAll('[data-dup-model]').forEach((btn) => {
            btn.addEventListener('click', async () => {
                try {
                    await invokeCmd('duplicate_model', { id: Number(btn.dataset.dupModel) });
                    showToast('Model baju diduplikat');
                    await loadModels();
                } catch (err) {
                    showToast(String(err), 'danger');
                }
            });
        });

        listEl.querySelectorAll('[data-del-model]').forEach((btn) => {
            btn.addEventListener('click', async () => {
                const ok = await confirmDialog({
                    title: 'Hapus Model Baju',
                    body: `Hapus model ${btn.dataset.modelName}`,
                    confirmText: 'Hapus',
                    confirmClass: 'btn-danger',
                });
                if (!ok) return;
                try {
                    await invokeCmd('delete_model', { id: Number(btn.dataset.delModel) });
                    showToast('Model baju dihapus');
                    await loadModels();
                } catch (err) {
                    showToast(String(err), 'danger');
                }
            });
        });
    }

    document.getElementById('models-add-btn').addEventListener('click', () => openModelFormModal(null, loadModels));
    catSelectEl.addEventListener('change', () => {
        selectedCategory = catSelectEl.value;
        loadModels();
    });
    searchEl.addEventListener('input', loadModels);
    await loadModels();
}

async function openModelFormModal(modelId, onSaved) {
    const [allMaterials, allCosts, detail] = await Promise.all([
        invokeCmd('list_materials', { search: null }),
        invokeCmd('list_cost_components'),
        modelId ? invokeCmd('get_model', { id: modelId }) : Promise.resolve(null),
    ]);

    const matRows = detail
        ? detail.materials.map((m) => ({
            material_id: m.material_id,
            consumption_per_pcs: formatDecimalInput(m.consumption_per_pcs),
        }))
        : (allMaterials[0] ? [{ material_id: allMaterials[0].id, consumption_per_pcs: '2' }] : []);

    const costMap = new Map();
    if (detail) {
        detail.costs.forEach((c) => costMap.set(c.cost_component_id, c));
    }

    const costTypeLabel = {
        per_pcs: 'Per Pcs',
        per_unit: 'Per Unit',
        percentage: 'Persentase',
    };

    const modalRoot = document.getElementById('modal-root');
    modalRoot.innerHTML = `
        <div class="modal fade" id="modelFormModal" tabindex="-1" aria-hidden="true">
            <div class="modal-dialog modal-lg modal-dialog-scrollable">
                <form id="model-modal-form" class="modal-content">
                    <div class="modal-header">
                        <h5 class="modal-title fw-bold">${detail ? 'Ubah Model Baju' : 'Tambah Model Baju'}</h5>
                        <button type="button" class="btn-close" data-bs-dismiss="modal" aria-label="Tutup"></button>
                    </div>
                    <div class="modal-body">
                        <div class="row g-2 mb-3">
                            <div class="col-12 col-md-4">
                                <label for="mdl-code" class="form-label small fw-semibold">Kode Model</label>
                                <input type="text" id="mdl-code" class="form-control" value="${escapeHtml(detail?.code || '')}" required>
                            </div>
                            <div class="col-12 col-md-5">
                                <label for="mdl-name" class="form-label small fw-semibold">Nama Model</label>
                                <input type="text" id="mdl-name" class="form-control" value="${escapeHtml(detail?.name || '')}" required>
                            </div>
                            <div class="col-12 col-md-3">
                                <label for="mdl-cat" class="form-label small fw-semibold">Kategori</label>
                                <input type="text" id="mdl-cat" class="form-control" value="${escapeHtml(detail?.category || 'Umum')}">
                            </div>
                        </div>

                        <div class="mb-3">
                            <div class="d-flex justify-content-between align-items-center mb-2">
                                <span class="fw-bold small">Bahan Kain (Pemakaian / Pcs)</span>
                                <button type="button" class="btn btn-outline-primary btn-sm" id="mdl-add-mat">Tambah Bahan</button>
                            </div>
                            <div id="mdl-mat-rows" class="d-flex flex-column gap-2"></div>
                        </div>

                        <div class="mb-3">
                            <div class="fw-bold small mb-2">Komponen Biaya (Price & Qty)</div>
                            <div class="d-flex flex-column gap-2" id="mdl-cost-rows">
                                ${allCosts.map((c) => {
                                    const existing = costMap.get(c.id);
                                    const checked = existing ? 'checked' : '';
                                    const rawVal = existing ? existing.value : c.default_value;
                                    const rawQty = existing ? existing.quantity : c.default_quantity;
                                    const isPct = c.calculation_type === 'percentage';
                                    const formattedVal = isPct ? formatDecimalInput(rawVal) : formatMoneyInput(rawVal);
                                    const formattedQty = formatDecimalInput(rawQty);
                                    const typeLbl = costTypeLabel[c.calculation_type] || c.calculation_type;
                                    return `
                                        <div class="mdl-cost-row">
                                            <input type="checkbox" class="form-check-input flex-shrink-0 mt-0 mdl-cost-chk" data-cost-id="${c.id}" ${checked}>
                                            <span class="fw-semibold flex-grow-1">${escapeHtml(c.name)} <span class="badge text-bg-light ms-1">${escapeHtml(typeLbl)}</span></span>
                                            <input type="text" class="form-control form-control-sm mdl-cost-val" data-cost-id="${c.id}" data-is-pct="${isPct ? '1' : '0'}" value="${escapeHtml(formattedVal)}" inputmode="decimal" placeholder="${isPct ? '%' : 'Price'}">
                                            <input type="text" class="form-control form-control-sm mdl-cost-qty" data-cost-id="${c.id}" value="${escapeHtml(formattedQty)}" inputmode="decimal" placeholder="Qty" ${c.calculation_type === 'per_unit' ? '' : 'disabled'}>
                                        </div>
                                    `;
                                }).join('')}
                            </div>
                        </div>

                        <div class="row g-2 align-items-end">
                            <div class="col-12 col-md-6">
                                <label for="mdl-sell" class="form-label small fw-semibold">Price Khusus (opsional, Rp.)</label>
                                <input type="text" id="mdl-sell" class="form-control" value="${escapeHtml(detail?.selling_price ? formatMoneyInput(detail.selling_price) : '')}" inputmode="decimal" placeholder="Kosongkan agar pakai hasil hitung">
                            </div>
                            <div class="col-12 col-md-6">
                                <div class="p-2 nb-amount-pill w-100">
                                    <div class="small fw-bold text-uppercase">Perkiraan Price Hitung</div>
                                    <div class="fw-bold fs-5" id="mdl-calc-preview">${escapeHtml(formatRupiah(detail?.calculated_price || 0))}</div>
                                </div>
                            </div>
                        </div>
                    </div>
                    <div class="modal-footer">
                        <button type="button" class="btn btn-light" data-bs-dismiss="modal">Batal</button>
                        <button type="submit" class="btn btn-primary">Simpan Model</button>
                    </div>
                </form>
            </div>
        </div>
    `;

    attachMoneyAutoFormat(document.getElementById('mdl-sell'));
    document.querySelectorAll('.mdl-cost-val[data-is-pct="0"]').forEach((el) => {
        attachMoneyAutoFormat(el);
    });

    const matContainer = document.getElementById('mdl-mat-rows');
    function renderMatRows() {
        matContainer.innerHTML = matRows.map((row, idx) => `
            <div class="d-flex gap-2 align-items-center">
                <select class="form-select form-select-sm mdl-mat-select" data-idx="${idx}">
                    ${allMaterials.map((m) => `<option value="${m.id}" ${m.id === row.material_id ? 'selected' : ''}>${escapeHtml(m.name)} (Price: ${escapeHtml(formatRupiah(m.price_per_meter))})</option>`).join('')}
                </select>
                <input type="text" class="form-control form-control-sm mdl-mat-cons" data-idx="${idx}" value="${escapeHtml(row.consumption_per_pcs)}" inputmode="decimal" placeholder="Meter">
                <button type="button" class="btn btn-outline-danger btn-sm mdl-mat-del" data-idx="${idx}" aria-label="Hapus baris">
                    <i class="bi bi-x-lg" aria-hidden="true"></i>
                </button>
            </div>
        `).join('');

        matContainer.querySelectorAll('.mdl-mat-select').forEach((sel) => {
            sel.addEventListener('change', () => {
                matRows[Number(sel.dataset.idx)].material_id = Number(sel.value);
                refreshPreview();
            });
        });
        matContainer.querySelectorAll('.mdl-mat-cons').forEach((inp) => {
            inp.addEventListener('input', () => {
                matRows[Number(inp.dataset.idx)].consumption_per_pcs = inp.value;
                refreshPreview();
            });
        });
        matContainer.querySelectorAll('.mdl-mat-del').forEach((btn) => {
            btn.addEventListener('click', () => {
                if (matRows.length <= 1) return;
                matRows.splice(Number(btn.dataset.idx), 1);
                renderMatRows();
                refreshPreview();
            });
        });
    }

    function buildPayload() {
        const costs = [];
        document.querySelectorAll('.mdl-cost-chk').forEach((chk, idx) => {
            if (!chk.checked) return;
            const cid = Number(chk.dataset.costId);
            const val = document.querySelector(`.mdl-cost-val[data-cost-id="${cid}"]`).value;
            const qty = document.querySelector(`.mdl-cost-qty[data-cost-id="${cid}"]`).value;
            costs.push({
                cost_component_id: cid,
                value: val,
                quantity: qty,
                show_in_customer_detail: null,
                sort_order: idx + 1,
            });
        });

        return {
            code: document.getElementById('mdl-code').value.trim(),
            name: document.getElementById('mdl-name').value.trim(),
            category: document.getElementById('mdl-cat').value.trim() || null,
            selling_price: document.getElementById('mdl-sell').value.trim() || null,
            materials: matRows.map((m, idx) => ({
                material_id: Number(m.material_id),
                consumption_per_pcs: String(m.consumption_per_pcs),
                sort_order: idx + 1,
            })),
            costs,
        };
    }

    async function refreshPreview() {
        try {
            const calc = await invokeCmd('calculate_model_preview', { input: buildPayload() });
            document.getElementById('mdl-calc-preview').textContent = formatRupiah(calc.calculated_price_per_pcs);
        } catch {
            // Biarkan preview sebelumnya jika input masih diketik
        }
    }

    document.getElementById('mdl-add-mat').addEventListener('click', () => {
        if (allMaterials.length === 0) return;
        matRows.push({ material_id: allMaterials[0].id, consumption_per_pcs: '1' });
        renderMatRows();
        refreshPreview();
    });

    document.querySelectorAll('.mdl-cost-chk, .mdl-cost-val, .mdl-cost-qty, #mdl-sell').forEach((el) => {
        el.addEventListener('input', refreshPreview);
        el.addEventListener('change', refreshPreview);
    });

    renderMatRows();
    refreshPreview();

    const modal = new bootstrap.Modal(document.getElementById('modelFormModal'));
    document.getElementById('model-modal-form').addEventListener('submit', async (e) => {
        e.preventDefault();
        try {
            const input = buildPayload();
            if (modelId) {
                await invokeCmd('update_model', { id: modelId, input });
                showToast('Model baju diperbarui');
            } else {
                await invokeCmd('create_model', { input });
                showToast('Model baju ditambahkan');
            }
            modal.hide();
            await onSaved();
        } catch (err) {
            showToast(String(err), 'danger');
        }
    });
    modal.show();
}
