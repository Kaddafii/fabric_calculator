import { invokeCmd } from '../common/api.js';
import {
    escapeHtml,
    formatDecimalInput,
    formatMeter,
    formatMoneyInput,
    formatMoneyLive,
    formatRupiah,
    parseFlexNumber,
} from '../common/format.js';
import { confirmDialog, renderSkeleton, showToast } from '../common/ui.js';

const SIZES = ['xs', 's', 'm', 'l', 'xl', 'xxl', 'os'];

export async function renderPoWizard(root, ctx, { orderId = null, readOnly = false }) {
    let activeTab = 'input';
    let gridMode = 'compact'; // 'compact' | 'full'
    let orderDetail = orderId ? await invokeCmd('get_order', { orderId }) : null;
    if (orderDetail && orderDetail.order.status === 'completed') {
        readOnly = true;
    }

    const models = await invokeCmd('list_models', { search: null });
    const modelById = new Map(models.map((m) => [m.id, m]));
    const modelByCode = new Map(models.map((m) => [m.code.toLowerCase(), m]));
    const modelByName = new Map(models.map((m) => [m.name.toLowerCase(), m]));

    let groupCounter = 0;
    let rowCounter = 0;
    let groups = [];
    const pendingTimers = new Map();
    const pendingDeletes = new Map(); // itemId -> { timer, promise? }
    let saveState = orderId ? 'saved' : 'unsaved';
    let headerDirty = false;

    function hydrateGroupsFromOrder() {
        const o = orderDetail?.order;
        const items = orderDetail?.items || [];
        const defaultTitle = o?.po_number || 'Grup PO 1';

        groups = [];
        groupCounter = 0;
        const map = new Map();

        items.forEach((item) => {
            const title = (item.po_group && item.po_group.trim()) ? item.po_group.trim() : defaultTitle;
            if (!map.has(title)) {
                groupCounter += 1;
                const grp = { id: `grp_${groupCounter}`, title, rows: [] };
                map.set(title, grp);
                groups.push(grp);
            }
            const model = modelById.get(item.garment_model_id);
            const consStr = item.konsum_override || model?.primary_consumption_per_pcs || '0';
            const row = {
                localId: `row_${++rowCounter}`,
                itemId: item.id,
                garmentModelId: item.garment_model_id,
                code: item.model_code_snapshot,
                style: item.model_name_snapshot,
                material: item.primary_material_name || model?.primary_material_name || '',
                color: item.color || '',
                sizes: { ...item.sizes },
                consumption: formatDecimalInput(consStr),
                otherConsumption: Number(model?.other_consumption_per_pcs || 0),
                priceOverride: item.selling_price_override ? formatMoneyInput(item.selling_price_override) : '',
                unitPrice: Number(item.unit_price || 0),
                customerPoRef: item.customer_po_reference || '',
                shipDate: item.ship_date || '',
                cancelDate: item.cancel_date || '',
                rowStatus: 'saved',
            };
            map.get(title).rows.push(row);
        });

        if (groups.length === 0) {
            groupCounter = 1;
            groups.push({
                id: 'grp_1',
                title: defaultTitle,
                rows: readOnly ? [] : [createEmptyRow()],
            });
        }
    }

    function createEmptyRow() {
        return {
            localId: `row_${++rowCounter}`,
            itemId: null,
            garmentModelId: null,
            code: '',
            style: '',
            material: '',
            color: '',
            sizes: { xs: 0, s: 0, m: 0, l: 0, xl: 0, xxl: 0, os: 0 },
            consumption: '',
            otherConsumption: 0,
            priceOverride: '',
            unitPrice: 0,
            customerPoRef: '',
            shipDate: '',
            cancelDate: '',
            rowStatus: 'empty',
        };
    }

    function computeRowNumbers(row) {
        const qty = SIZES.reduce((acc, sz) => acc + Math.max(0, Number(row.sizes[sz] || 0)), 0);
        const cons = parseFlexNumber(row.consumption);
        const otherCons = Number(row.otherConsumption || 0);
        const meters = qty * cons;
        const totalAllMeters = qty * (cons + otherCons);
        const customPrice = parseFlexNumber(row.priceOverride);
        const price = customPrice > 0 ? customPrice : Number(row.unitPrice || 0);
        const amount = qty * price;
        return { qty, cons, otherCons, meters, totalAllMeters, price, amount };
    }

    function computeGrandTotals() {
        let totalQty = 0;
        let totalMeters = 0;
        let totalAmount = 0;
        let savedRowCount = 0;

        groups.forEach((g) => {
            g.rows.forEach((r) => {
                const c = computeRowNumbers(r);
                totalQty += c.qty;
                totalMeters += c.totalAllMeters;
                totalAmount += c.amount;
                if (r.itemId) savedRowCount += 1;
            });
        });

        return { totalQty, totalMeters, totalAmount, savedRowCount };
    }

    function hasPartialRows() {
        return groups.some((g) => g.rows.some((r) => {
            const { qty } = computeRowNumbers(r);
            const isBlank = !r.garmentModelId && !r.color.trim() && qty === 0;
            return !isBlank && (!r.garmentModelId || !r.color.trim() || qty <= 0);
        }));
    }

    function isCompletelyBlankForm() {
        if (orderId) return false;
        const poNum = document.getElementById('po-hdr-num')?.value.trim() || '';
        const cust = document.getElementById('po-hdr-cust')?.value.trim() || '';
        const deliv = document.getElementById('po-hdr-deliv')?.value.trim() || '';
        if (poNum || cust || deliv) return false;
        return groups.every((g) => g.rows.every((r) => {
            const { qty } = computeRowNumbers(r);
            return !r.garmentModelId && !r.color.trim() && qty === 0;
        }));
    }

    function syncSaveBadgeAfterPersist() {
        if (hasPartialRows()) {
            setSaveState('pending');
        } else if (pendingTimers.size > 0) {
            updateSummaryUi();
        } else if (!orderId || headerDirty) {
            setSaveState('unsaved');
        } else {
            setSaveState('saved');
        }
    }

    function updateSummaryUi() {
        const t = computeGrandTotals();
        const stickQty = document.getElementById('sticky-total-qty');
        const stickMeters = document.getElementById('sticky-total-meters');
        const stickAmt = document.getElementById('sticky-total-amount');
        const badgeEl = document.getElementById('po-save-badge');

        if (stickQty) stickQty.textContent = `${t.totalQty} pcs`;
        if (stickMeters) stickMeters.textContent = formatMeter(t.totalMeters);
        if (stickAmt) stickAmt.textContent = formatRupiah(t.totalAmount);

        if (badgeEl) {
            const labels = {
                unsaved: ['save-badge-unsaved', 'Belum disimpan'],
                saved: ['save-badge-saved', 'Tersimpan'],
                saving: ['save-badge-saving', 'Menyimpan'],
                pending: ['save-badge-pending', 'Lengkapi baris'],
                error: ['save-badge-error', 'Gagal simpan'],
            };
            const [cls, text] = labels[saveState] || labels.unsaved;
            badgeEl.className = `save-badge ${cls}`;
            badgeEl.textContent = text;
        }
    }

    function setSaveState(nextState) {
        saveState = nextState;
        updateSummaryUi();
    }

    function findRow(localId) {
        for (const group of groups) {
            const row = group.rows.find((r) => r.localId === localId);
            if (row) return { group, row };
        }
        return null;
    }

    async function ensureOrderExists() {
        if (orderId) return orderId;
        const custInput = document.getElementById('po-hdr-cust');
        const customerName = custInput ? custInput.value.trim() : '';
        if (!customerName) {
            custInput?.focus();
            setSaveState('pending');
            showToast('Isi nama pelanggan terlebih dahulu', 'danger');
            return null;
        }
        const poNumber = document.getElementById('po-hdr-num')?.value.trim() || null;
        const orderDate = document.getElementById('po-hdr-date')?.value || null;
        const deliveryDate = document.getElementById('po-hdr-deliv')?.value || null;
        const created = await invokeCmd('create_order', {
            input: {
                po_number: poNumber,
                customer_name: customerName,
                order_date: orderDate,
                delivery_date: deliveryDate,
                notes: null,
            },
        });
        orderDetail = created;
        orderId = created.order.id;

        const numInput = document.getElementById('po-hdr-num');
        if (numInput && !numInput.value.trim()) numInput.value = created.order.po_number;
        headerDirty = false;

        root.querySelectorAll('[data-po-tab]').forEach((btn) => {
            btn.disabled = false;
        });
        return orderId;
    }

    async function saveHeaderAuto() {
        if (!orderId || readOnly) return;
        const poNumber = document.getElementById('po-hdr-num')?.value.trim() || '';
        const customerName = document.getElementById('po-hdr-cust')?.value.trim() || '';
        const orderDate = document.getElementById('po-hdr-date')?.value || '';
        const deliveryDate = document.getElementById('po-hdr-deliv')?.value || null;
        if (!poNumber || !customerName || !orderDate) {
            headerDirty = true;
            setSaveState('unsaved');
            return;
        }

        setSaveState('saving');
        try {
            const updated = await invokeCmd('update_order_header', {
                orderId,
                input: {
                    po_number: poNumber,
                    customer_name: customerName,
                    order_date: orderDate,
                    delivery_date: deliveryDate,
                    notes: orderDetail?.order?.notes || null,
                },
            });
            orderDetail = updated;
            headerDirty = false;
            syncSaveBadgeAfterPersist();
        } catch (err) {
            setSaveState('error');
            showToast(String(err), 'danger');
        }
    }

    function scheduleRowSave(localId) {
        if (readOnly) return;
        const prev = pendingTimers.get(localId);
        if (prev) clearTimeout(prev);
        const timer = setTimeout(() => {
            pendingTimers.delete(localId);
            persistRow(localId);
        }, 450);
        pendingTimers.set(localId, timer);
    }

    async function flushPendingChanges() {
        const timerIds = Array.from(pendingTimers.keys());
        for (const localId of timerIds) {
            clearTimeout(pendingTimers.get(localId));
            pendingTimers.delete(localId);
            await persistRow(localId);
        }

        const deleteIds = Array.from(pendingDeletes.keys());
        for (const itemId of deleteIds) {
            const entry = pendingDeletes.get(itemId);
            clearTimeout(entry.timer);
            pendingDeletes.delete(itemId);
            try {
                orderDetail = await invokeCmd('remove_order_item', { itemId });
            } catch {
                // Abaikan jika item sudah terhapus
            }
        }
    }

    async function persistRow(localId) {
        if (readOnly) return;
        const found = findRow(localId);
        if (!found) return;
        const { group, row } = found;
        const { qty } = computeRowNumbers(row);

        const isBlank = !row.garmentModelId && !row.color.trim() && qty === 0;
        if (isBlank && !row.itemId) {
            row.rowStatus = 'empty';
            return;
        }

        if (!row.garmentModelId || !row.color.trim() || qty <= 0) {
            row.rowStatus = 'pending';
            setSaveState('pending');
            return;
        }

        const targetOrderId = await ensureOrderExists();
        if (!targetOrderId) return;

        setSaveState('saving');
        const payload = {
            garment_model_id: row.garmentModelId,
            color: row.color.trim(),
            sizes: {
                xs: Math.max(0, Number(row.sizes.xs || 0)),
                s: Math.max(0, Number(row.sizes.s || 0)),
                m: Math.max(0, Number(row.sizes.m || 0)),
                l: Math.max(0, Number(row.sizes.l || 0)),
                xl: Math.max(0, Number(row.sizes.xl || 0)),
                xxl: Math.max(0, Number(row.sizes.xxl || 0)),
                os: Math.max(0, Number(row.sizes.os || 0)),
            },
            selling_price_override: row.priceOverride.trim() || null,
            konsum_override: row.consumption.trim() || null,
            po_group: group.title.trim() || null,
            customer_po_reference: row.customerPoRef.trim() || null,
            ship_date: row.shipDate.trim() || null,
            cancel_date: row.cancelDate.trim() || null,
        };

        try {
            if (row.itemId) {
                orderDetail = await invokeCmd('update_order_item', { itemId: row.itemId, input: payload });
            } else {
                const prevIds = new Set((orderDetail?.items || []).map((i) => i.id));
                orderDetail = await invokeCmd('add_order_item', { orderId: targetOrderId, input: payload });
                const newItem = orderDetail.items.find((i) => !prevIds.has(i.id));
                if (newItem) {
                    row.itemId = newItem.id;
                    row.unitPrice = Number(newItem.unit_price || row.unitPrice);
                }
            }
            row.rowStatus = 'saved';
            syncSaveBadgeAfterPersist();
            updateRowComputedCells(row);
        } catch (err) {
            row.rowStatus = 'error';
            setSaveState('error');
            showToast(String(err), 'danger');
        }
    }

    function updateRowComputedCells(row) {
        const tr = root.querySelector(`tr[data-row-id="${row.localId}"]`);
        if (!tr) return;
        const c = computeRowNumbers(row);
        const qtyEl = tr.querySelector('[data-cell="qty"]');
        const metersEl = tr.querySelector('[data-cell="meters"]');
        const amtEl = tr.querySelector('[data-cell="amount"]');
        if (qtyEl) qtyEl.textContent = String(c.qty);
        if (metersEl) metersEl.textContent = c.meters > 0 ? formatMeter(c.meters) : '0 m';
        if (amtEl) amtEl.textContent = formatRupiah(c.amount);
        updateSummaryUi();
    }

    function applyModelToRow(row, model) {
        row.garmentModelId = model.id;
        row.code = model.code;
        row.style = model.name;
        row.material = model.primary_material_name || '';
        row.consumption = model.primary_consumption_per_pcs
            ? formatDecimalInput(model.primary_consumption_per_pcs)
            : '';
        row.otherConsumption = Number(model.other_consumption_per_pcs || 0);
        row.unitPrice = Number(model.effective_price || 0);

        const tr = root.querySelector(`tr[data-row-id="${row.localId}"]`);
        if (!tr) return;
        const codeIn = tr.querySelector('[data-field="code"]');
        const styleIn = tr.querySelector('[data-field="style"]');
        const matEl = tr.querySelector('[data-cell="material"]');
        const consIn = tr.querySelector('[data-field="consumption"]');
        const priceIn = tr.querySelector('[data-field="priceOverride"]');
        if (codeIn && codeIn.value !== row.code) codeIn.value = row.code;
        if (styleIn && styleIn.value !== row.style) styleIn.value = row.style;
        if (matEl) matEl.textContent = row.material || '';
        if (consIn) consIn.value = row.consumption;
        if (priceIn && !row.priceOverride) {
            priceIn.placeholder = formatMoneyInput(row.unitPrice);
        }
        updateRowComputedCells(row);
        scheduleRowSave(row.localId);
    }

    function openModelPickerModal(group) {
        const modalRoot = document.getElementById('modal-root');
        modalRoot.innerHTML = `
            <div class="modal fade" id="poModelPickerModal" tabindex="-1" aria-hidden="true">
                <div class="modal-dialog modal-lg modal-dialog-scrollable">
                    <div class="modal-content">
                        <div class="modal-header">
                            <h5 class="modal-title fw-bold">Pilih Model Baju</h5>
                            <button type="button" class="btn-close" data-bs-dismiss="modal" aria-label="Tutup"></button>
                        </div>
                        <div class="modal-body">
                            <input type="search" id="picker-model-search" class="form-control mb-3" placeholder="Cari kode, nama, atau bahan model">
                            <div id="picker-model-list"></div>
                        </div>
                    </div>
                </div>
            </div>
        `;
        const modalEl = document.getElementById('poModelPickerModal');
        const modal = new bootstrap.Modal(modalEl);
        const searchEl = document.getElementById('picker-model-search');
        const listEl = document.getElementById('picker-model-list');

        function renderPickerList() {
            const q = searchEl.value.trim().toLowerCase();
            const filtered = models.filter((m) =>
                !q
                || m.code.toLowerCase().includes(q)
                || m.name.toLowerCase().includes(q)
                || (m.primary_material_name || '').toLowerCase().includes(q)
            );
            if (filtered.length === 0) {
                listEl.innerHTML = '<div class="empty-state-box">Tidak ada model baju yang cocok</div>';
                return;
            }
            listEl.innerHTML = filtered.map((m) => `
                <div class="model-picker-item" data-choose-model="${m.id}">
                    <div>
                        <div class="d-flex align-items-center gap-2 flex-wrap">
                            <span class="badge text-bg-light">${escapeHtml(m.code)}</span>
                            <span class="fw-bold">${escapeHtml(m.name)}</span>
                        </div>
                        <div class="small fw-semibold text-secondary mt-1">
                            ${escapeHtml(m.primary_material_name || '')} | Kain/Pcs: ${escapeHtml(formatDecimalInput(m.primary_consumption_per_pcs || '0'))} m
                        </div>
                    </div>
                    <div class="nb-amount-text">${escapeHtml(formatRupiah(m.effective_price))}</div>
                </div>
            `).join('');

            listEl.querySelectorAll('[data-choose-model]').forEach((itemEl) => {
                itemEl.addEventListener('click', () => {
                    const model = modelById.get(Number(itemEl.dataset.chooseModel));
                    if (!model) return;
                    let targetRow = group.rows.find((r) => !r.garmentModelId && !r.itemId);
                    if (!targetRow) {
                        targetRow = createEmptyRow();
                        group.rows.push(targetRow);
                    }
                    modal.hide();
                    const bodyEl = document.getElementById('po-tab-body');
                    renderInputGrid(bodyEl);
                    applyModelToRow(targetRow, model);
                    bodyEl.querySelector(`tr[data-row-id="${targetRow.localId}"] [data-field="color"]`)?.focus();
                });
            });
        }

        searchEl.addEventListener('input', renderPickerList);
        renderPickerList();
        modal.show();
        modalEl.addEventListener('shown.bs.modal', () => searchEl.focus(), { once: true });
    }

    function renderDatalists() {
        const codeOpts = models
            .map((m) => `<option value="${escapeHtml(m.code)}">${escapeHtml(m.name)}</option>`)
            .join('');
        const nameOpts = models
            .map((m) => `<option value="${escapeHtml(m.name)}">${escapeHtml(m.code)}</option>`)
            .join('');
        return `
            <datalist id="po-model-codes-list">${codeOpts}</datalist>
            <datalist id="po-model-names-list">${nameOpts}</datalist>
        `;
    }

    async function renderShell() {
        const o = orderDetail?.order;
        const today = new Date().toISOString().slice(0, 10);
        const statusBadge = o
            ? (o.status === 'completed'
                ? '<span class="badge text-bg-success" id="po-status-badge">Selesai</span>'
                : '<span class="badge text-bg-secondary" id="po-status-badge">Draft</span>')
            : '<span class="badge text-bg-light" id="po-status-badge">PO Baru</span>';

        root.innerHTML = `
            ${renderDatalists()}
            <div class="pos-page-pad-summary">
                <div class="card-solid p-3 mb-3">
                    <div class="d-flex flex-wrap align-items-center justify-content-between gap-2 pb-3 mb-3 border-bottom border-dark">
                        <div class="d-flex align-items-center gap-2 flex-wrap">
                            <button type="button" class="btn btn-light btn-sm" id="po-back-btn">
                                <i class="bi bi-arrow-left" aria-hidden="true"></i>
                                <span>Kembali</span>
                            </button>
                            ${statusBadge}
                            ${!readOnly ? '<span class="save-badge save-badge-unsaved" id="po-save-badge">Belum disimpan</span>' : ''}
                        </div>
                        <div class="d-flex align-items-center gap-2 flex-wrap">
                            ${!readOnly ? `
                                <button type="button" class="btn btn-primary btn-sm" id="po-save-draft-btn">
                                    <i class="bi bi-floppy" aria-hidden="true"></i>
                                    <span>Simpan Draft</span>
                                </button>
                            ` : `
                                <button type="button" class="btn btn-primary btn-sm" id="po-reopen-btn">Buka Kembali</button>
                            `}
                            ${o ? `
                                <div class="dropdown">
                                    <button class="btn btn-light btn-sm dropdown-toggle" type="button" data-bs-toggle="dropdown" aria-expanded="false">Lainnya</button>
                                    <ul class="dropdown-menu dropdown-menu-end">
                                        <li><button type="button" class="dropdown-item" id="po-act-excel">Unduh Lembar PO Excel</button></li>
                                        <li><button type="button" class="dropdown-item" id="po-act-dup">Duplikat PO</button></li>
                                        ${!readOnly ? '<li><hr class="dropdown-divider"></li><li><button type="button" class="dropdown-item text-danger" id="po-act-del">Hapus PO</button></li>' : ''}
                                    </ul>
                                </div>
                            ` : ''}
                        </div>
                    </div>

                    <div class="row g-2 align-items-end">
                        <div class="col-12 col-md-4">
                            <label for="po-hdr-num" class="pos-head-mini-label">Nomor / Judul PO</label>
                            <input type="text" id="po-hdr-num" class="form-control form-control-sm fw-bold" value="${escapeHtml(o?.po_number || '')}" placeholder="Otomatis jika kosong" ${readOnly ? 'disabled' : ''}>
                        </div>
                        <div class="col-12 col-md-4">
                            <label for="po-hdr-cust" class="pos-head-mini-label">Pelanggan</label>
                            <input type="text" id="po-hdr-cust" class="form-control form-control-sm" value="${escapeHtml(o?.customer_name || '')}" placeholder="Nama butik atau pelanggan" ${readOnly ? 'disabled' : ''}>
                        </div>
                        <div class="col-6 col-md-2">
                            <label for="po-hdr-date" class="pos-head-mini-label">Tanggal Pesanan</label>
                            <input type="date" id="po-hdr-date" class="form-control form-control-sm" value="${escapeHtml(o?.order_date || today)}" ${readOnly ? 'disabled' : ''}>
                        </div>
                        <div class="col-6 col-md-2">
                            <label for="po-hdr-deliv" class="pos-head-mini-label">Tanggal Kirim</label>
                            <input type="date" id="po-hdr-deliv" class="form-control form-control-sm" value="${escapeHtml(o?.delivery_date || '')}" ${readOnly ? 'disabled' : ''}>
                        </div>
                    </div>
                </div>

                <div class="d-flex flex-wrap align-items-end justify-content-between gap-2 mb-3">
                    <ul class="nav nav-tabs pos-nav-tabs flex-grow-1 mb-0" role="tablist">
                        <li class="nav-item" role="presentation">
                            <button type="button" class="nav-link ${activeTab === 'input' ? 'active' : ''}" data-po-tab="input">
                                <i class="bi bi-pencil-square me-1" aria-hidden="true"></i>
                                <span>Input</span>
                            </button>
                        </li>
                        <li class="nav-item" role="presentation">
                            <button type="button" class="nav-link ${activeTab === 'kain' ? 'active' : ''}" data-po-tab="kain" ${!o ? 'disabled' : ''}>
                                <i class="bi bi-layers me-1" aria-hidden="true"></i>
                                <span>Kain</span>
                            </button>
                        </li>
                        <li class="nav-item" role="presentation">
                            <button type="button" class="nav-link ${activeTab === 'biaya' ? 'active' : ''}" data-po-tab="biaya" ${!o ? 'disabled' : ''}>
                                <i class="bi bi-cash-stack me-1" aria-hidden="true"></i>
                                <span>Biaya</span>
                            </button>
                        </li>
                    </ul>
                    ${activeTab === 'input' ? `
                        <div class="po-mode-toggle" role="group" aria-label="Mode kolom tabel">
                            <button type="button" class="po-mode-btn ${gridMode === 'compact' ? 'active' : ''}" data-grid-mode="compact">Ringkas</button>
                            <button type="button" class="po-mode-btn ${gridMode === 'full' ? 'active' : ''}" data-grid-mode="full">Lengkap</button>
                        </div>
                    ` : ''}
                </div>

                <div id="po-tab-body"></div>
            </div>

            <div class="sticky-summary-bar">
                <div class="container-fluid px-0">
                    <div class="d-flex flex-wrap align-items-center justify-content-between gap-2">
                        <div class="d-flex flex-wrap align-items-center gap-2">
                            <div class="summary-metric-box">
                                <div class="summary-metric-label">Total Qty</div>
                                <div class="summary-metric-value" id="sticky-total-qty">0 pcs</div>
                            </div>
                            <div class="summary-metric-box summary-metric-box-teal">
                                <div class="summary-metric-label">Total Kain (m)</div>
                                <div class="summary-metric-value" id="sticky-total-meters">0 m</div>
                            </div>
                        </div>
                        <div class="summary-metric-box summary-metric-box-yellow text-end">
                            <div class="summary-metric-label">Total Amount (Rp.)</div>
                            <div class="summary-metric-value-accent" id="sticky-total-amount">Rp. 0</div>
                        </div>
                    </div>
                </div>
            </div>
        `;

        document.getElementById('po-back-btn').addEventListener('click', async () => {
            if (!readOnly && !isCompletelyBlankForm()) {
                await flushPendingChanges();
                if (!orderId || headerDirty || hasPartialRows()) {
                    const ok = await confirmDialog({
                        title: 'Perubahan Belum Disimpan',
                        body: 'Draft PO belum disimpan atau masih ada baris yang belum lengkap',
                        confirmText: 'Tinggalkan',
                        confirmClass: 'btn-danger',
                    });
                    if (!ok) return;
                }
            }
            ctx.navigate(readOnly ? 'history' : 'active_po');
        });

        root.querySelectorAll('[data-po-tab]').forEach((btn) => {
            btn.addEventListener('click', async () => {
                await flushPendingChanges();
                activeTab = btn.dataset.poTab;
                await renderShell();
            });
        });

        root.querySelectorAll('[data-grid-mode]').forEach((btn) => {
            btn.addEventListener('click', () => {
                gridMode = btn.dataset.gridMode;
                root.querySelectorAll('[data-grid-mode]').forEach((b) => {
                    b.classList.toggle('active', b.dataset.gridMode === gridMode);
                });
                const bodyEl = document.getElementById('po-tab-body');
                if (activeTab === 'input' && bodyEl) renderInputGrid(bodyEl);
            });
        });

        if (!readOnly) {
            ['po-hdr-num', 'po-hdr-cust', 'po-hdr-date', 'po-hdr-deliv'].forEach((id) => {
                const el = document.getElementById(id);
                el?.addEventListener('input', () => {
                    headerDirty = true;
                    setSaveState('unsaved');
                });
                el?.addEventListener('change', () => {
                    if (orderId) saveHeaderAuto();
                });
            });
        }

        document.getElementById('po-save-draft-btn')?.addEventListener('click', handleSaveDraft);
        document.getElementById('po-reopen-btn')?.addEventListener('click', handleReopen);
        document.getElementById('po-act-excel')?.addEventListener('click', async () => {
            await flushPendingChanges();
            exportWithToast('export_po_excel_dialog', { orderId });
        });
        document.getElementById('po-act-dup')?.addEventListener('click', handleDuplicate);
        document.getElementById('po-act-del')?.addEventListener('click', handleDelete);

        const bodyEl = document.getElementById('po-tab-body');
        if (activeTab === 'input') {
            renderInputGrid(bodyEl);
        } else if (activeTab === 'kain' && o) {
            bodyEl.innerHTML = renderSkeleton('table');
            await renderFabricTab(bodyEl);
        } else if (activeTab === 'biaya' && o) {
            bodyEl.innerHTML = renderSkeleton('table');
            await renderCostTab(bodyEl);
        }
        updateSummaryUi();
    }

    function renderInputGrid(bodyEl) {
        const disabledAttr = readOnly ? 'disabled' : '';
        const modeClass = gridMode === 'full' ? 'mode-full' : 'mode-compact';
        bodyEl.innerHTML = `
            <div class="d-flex flex-column gap-3 mb-3" id="pos-groups-container">
                ${groups.map((group) => `
                    <div class="pos-po-group-card" data-group-id="${group.id}">
                        <div class="pos-po-group-header">
                            <div class="d-flex align-items-center gap-2 flex-grow-1">
                                <i class="bi bi-folder2-open fs-5" aria-hidden="true"></i>
                                <input type="text" class="pos-po-title-input" data-group-title="${group.id}" value="${escapeHtml(group.title)}" placeholder="Nama Grup PO" ${disabledAttr}>
                            </div>
                            ${readOnly ? '' : `
                                <div class="d-flex align-items-center gap-2">
                                    <button type="button" class="btn btn-light btn-sm" data-open-picker="${group.id}">
                                        <i class="bi bi-search" aria-hidden="true"></i>
                                        <span>Pilih Model</span>
                                    </button>
                                    ${groups.length > 1 ? `
                                        <button type="button" class="btn btn-outline-danger btn-sm" data-del-group="${group.id}" aria-label="Hapus grup PO">
                                            <i class="bi bi-trash" aria-hidden="true"></i>
                                        </button>
                                    ` : ''}
                                </div>
                            `}
                        </div>

                        <div class="pos-excel-table-container">
                            <table class="pos-excel-table ${modeClass}">
                                <thead>
                                    <tr>
                                        <th class="col-sticky-code">CODE</th>
                                        <th class="col-style">STYLE</th>
                                        <th class="col-material col-extra">MATERIAL</th>
                                        <th class="col-sticky-color">COLOR</th>
                                        ${SIZES.map((sz) => `<th class="col-size">${sz.toUpperCase()}</th>`).join('')}
                                        <th class="col-calc-head">QTY</th>
                                        <th class="col-meter">KAIN/PCS (m)</th>
                                        <th class="col-calc-head col-meter">TOTAL KAIN (m)</th>
                                        <th class="col-price">PRICE (Rp.)</th>
                                        <th class="col-calc-head col-amount">AMOUNT (Rp.)</th>
                                        <th class="col-shipping-po col-extra">REF PO</th>
                                        <th class="col-shipping-date col-ship-date-asap col-extra">SHIP DATE</th>
                                        <th class="col-shipping-date col-extra">CANCEL DATE</th>
                                        <th class="col-action">AKSI</th>
                                    </tr>
                                </thead>
                                <tbody>
                                    ${group.rows.length === 0 ? `
                                        <tr><td colspan="20" class="text-center text-secondary py-4 fw-bold">Belum ada baris pada grup ini</td></tr>
                                    ` : group.rows.map((row) => renderGridRow(row, disabledAttr)).join('')}
                                </tbody>
                            </table>
                        </div>

                        ${readOnly ? '' : `
                            <div class="pos-po-group-footer">
                                <button type="button" class="btn btn-primary btn-sm" data-add-row="${group.id}">
                                    <i class="bi bi-plus-lg" aria-hidden="true"></i>
                                    <span>Tambah Baris</span>
                                </button>
                                <span class="small fw-semibold text-secondary">Enter untuk baris baru | Tab untuk sel berikutnya</span>
                            </div>
                        `}
                    </div>
                `).join('')}
            </div>

            ${readOnly ? '' : `
                <button type="button" class="btn btn-light btn-sm px-3" id="pos-add-group-btn">
                    <i class="bi bi-folder-plus" aria-hidden="true"></i>
                    <span>Tambah Grup PO Baru</span>
                </button>
            `}
        `;

        bindGridEvents(bodyEl);
    }

    function renderGridRow(row, disabledAttr) {
        const c = computeRowNumbers(row);
        const pricePlaceholder = row.unitPrice > 0 ? formatMoneyInput(row.unitPrice) : '0';
        const isAsap = String(row.shipDate || '').trim().toUpperCase() === 'ASAP';
        const shipDateVal = isAsap ? '' : String(row.shipDate || '').slice(0, 10);
        const cancelDateVal = String(row.cancelDate || '').slice(0, 10);
        return `
            <tr data-row-id="${row.localId}">
                <td class="col-sticky-code">
                    <input type="text" list="po-model-codes-list" class="pos-grid-cell-input fw-semibold" data-field="code" value="${escapeHtml(row.code)}" placeholder="Kode" ${disabledAttr}>
                </td>
                <td class="col-style">
                    <input type="text" list="po-model-names-list" class="pos-grid-cell-input" data-field="style" value="${escapeHtml(row.style)}" placeholder="Pilih model" ${disabledAttr}>
                </td>
                <td class="col-material col-extra" data-cell="material">${escapeHtml(row.material)}</td>
                <td class="col-sticky-color">
                    <input type="text" class="pos-grid-cell-input" data-field="color" value="${escapeHtml(row.color)}" placeholder="Warna" ${disabledAttr}>
                </td>
                ${SIZES.map((sz) => `
                    <td class="col-size">
                        <input type="number" min="0" inputmode="numeric" class="pos-grid-cell-input pos-grid-cell-num" data-field="size_${sz}" value="${Number(row.sizes[sz] || 0)}" ${disabledAttr}>
                    </td>
                `).join('')}
                <td class="col-calc-cell" data-cell="qty">${c.qty}</td>
                <td class="col-meter">
                    <input type="text" inputmode="decimal" class="pos-grid-cell-input pos-grid-cell-num" data-field="consumption" value="${escapeHtml(row.consumption)}" placeholder="0" ${disabledAttr}>
                </td>
                <td class="col-calc-cell col-meter" data-cell="meters">${c.meters > 0 ? escapeHtml(formatMeter(c.meters)) : '0 m'}</td>
                <td class="col-price">
                    <input type="text" inputmode="decimal" class="pos-grid-cell-input pos-grid-cell-right" data-field="priceOverride" value="${escapeHtml(row.priceOverride)}" placeholder="${escapeHtml(pricePlaceholder)}" ${disabledAttr}>
                </td>
                <td class="col-calc-cell col-amount" data-cell="amount">${escapeHtml(formatRupiah(c.amount))}</td>
                <td class="col-shipping-po col-extra">
                    <input type="text" class="pos-grid-cell-input" data-field="customerPoRef" value="${escapeHtml(row.customerPoRef)}" placeholder="Opsional" ${disabledAttr}>
                </td>
                <td class="col-shipping-date col-ship-date-asap col-extra">
                    <div class="ship-date-cell">
                        <input type="date" class="pos-grid-cell-input" data-field="shipDate" value="${escapeHtml(shipDateVal)}" ${disabledAttr}>
                        <button type="button" class="btn-asap-toggle ${isAsap ? 'active' : ''}" data-toggle-asap="${row.localId}" ${disabledAttr}>ASAP</button>
                    </div>
                </td>
                <td class="col-shipping-date col-extra">
                    <input type="date" class="pos-grid-cell-input" data-field="cancelDate" value="${escapeHtml(cancelDateVal)}" ${disabledAttr}>
                </td>
                <td class="col-action">
                    ${readOnly ? '' : `
                        <button type="button" class="btn btn-outline-danger btn-sm py-1 px-2" data-del-row="${row.localId}" aria-label="Hapus baris">
                            <i class="bi bi-x-lg" aria-hidden="true"></i>
                        </button>
                    `}
                </td>
            </tr>
        `;
    }

    function bindGridEvents(bodyEl) {
        bodyEl.querySelectorAll('[data-open-picker]').forEach((btn) => {
            btn.addEventListener('click', () => {
                const grp = groups.find((g) => g.id === btn.dataset.openPicker);
                if (grp) openModelPickerModal(grp);
            });
        });

        bodyEl.querySelectorAll('[data-group-title]').forEach((inp) => {
            inp.addEventListener('change', () => {
                const grp = groups.find((g) => g.id === inp.dataset.groupTitle);
                if (!grp) return;
                grp.title = inp.value.trim() || grp.title;
                grp.rows.forEach((r) => {
                    if (r.itemId) scheduleRowSave(r.localId);
                });
            });
        });

        bodyEl.querySelectorAll('[data-add-row]').forEach((btn) => {
            btn.addEventListener('click', () => {
                const grp = groups.find((g) => g.id === btn.dataset.addRow);
                if (!grp) return;
                const newRow = createEmptyRow();
                grp.rows.push(newRow);
                renderInputGrid(bodyEl);
                bodyEl.querySelector(`tr[data-row-id="${newRow.localId}"] [data-field="code"]`)?.focus();
            });
        });

        bodyEl.querySelectorAll('[data-del-group]').forEach((btn) => {
            btn.addEventListener('click', async () => {
                const grp = groups.find((g) => g.id === btn.dataset.delGroup);
                if (!grp) return;
                const hasSaved = grp.rows.some((r) => r.itemId);
                if (hasSaved) {
                    const ok = await confirmDialog({
                        title: 'Hapus Grup PO',
                        body: `Hapus grup ${grp.title} beserta semua item di dalamnya`,
                        confirmText: 'Hapus Grup',
                        confirmClass: 'btn-danger',
                    });
                    if (!ok) return;
                }
                for (const row of grp.rows) {
                    if (row.itemId) {
                        orderDetail = await invokeCmd('remove_order_item', { itemId: row.itemId });
                    }
                }
                groups = groups.filter((g) => g.id !== grp.id);
                renderInputGrid(bodyEl);
                updateSummaryUi();
            });
        });

        document.getElementById('pos-add-group-btn')?.addEventListener('click', () => {
            groupCounter += 1;
            const title = `Grup PO ${groupCounter}`;
            groups.push({ id: `grp_${groupCounter}`, title, rows: [createEmptyRow()] });
            renderInputGrid(bodyEl);
        });

        bodyEl.querySelectorAll('[data-del-row]').forEach((btn) => {
            btn.addEventListener('click', () => {
                const found = findRow(btn.dataset.delRow);
                if (!found) return;
                const { group, row } = found;
                const rowIdx = group.rows.indexOf(row);
                const pending = pendingTimers.get(row.localId);
                if (pending) {
                    clearTimeout(pending);
                    pendingTimers.delete(row.localId);
                }

                const snapshotRow = { ...row, sizes: { ...row.sizes } };
                group.rows = group.rows.filter((r) => r.localId !== row.localId);
                if (group.rows.length === 0) {
                    group.rows.push(createEmptyRow());
                }
                renderInputGrid(bodyEl);
                updateSummaryUi();

                if (snapshotRow.itemId) {
                    const itemId = snapshotRow.itemId;
                    const timer = setTimeout(async () => {
                        pendingDeletes.delete(itemId);
                        try {
                            orderDetail = await invokeCmd('remove_order_item', { itemId });
                        } catch (err) {
                            showToast(String(err), 'danger');
                        }
                    }, 5000);
                    pendingDeletes.set(itemId, { timer });

                    showToast('Baris dihapus', 'success', {
                        delay: 5200,
                        actionLabel: 'Urungkan',
                        onAction: () => {
                            const del = pendingDeletes.get(itemId);
                            if (del) {
                                clearTimeout(del.timer);
                                pendingDeletes.delete(itemId);
                            }
                            group.rows = group.rows.filter((r) => r.garmentModelId || r.color.trim() || r.itemId);
                            group.rows.splice(Math.min(rowIdx, group.rows.length), 0, snapshotRow);
                            renderInputGrid(bodyEl);
                            updateSummaryUi();
                        },
                    });
                }
            });
        });

        bodyEl.querySelectorAll('[data-toggle-asap]').forEach((btn) => {
            btn.addEventListener('click', () => {
                const found = findRow(btn.dataset.toggleAsap);
                if (!found) return;
                const { row } = found;
                const isNowAsap = String(row.shipDate || '').trim().toUpperCase() !== 'ASAP';
                row.shipDate = isNowAsap ? 'ASAP' : '';
                btn.classList.toggle('active', isNowAsap);
                const dateIn = btn.closest('td')?.querySelector('[data-field="shipDate"]');
                if (dateIn && isNowAsap) dateIn.value = '';
                scheduleRowSave(row.localId);
            });
        });

        bodyEl.querySelectorAll('tr[data-row-id] .pos-grid-cell-input').forEach((input) => {
            const tr = input.closest('tr[data-row-id]');
            const localId = tr.dataset.rowId;
            const field = input.dataset.field;

            input.addEventListener('input', () => {
                const found = findRow(localId);
                if (!found) return;
                const { row } = found;

                if (field === 'code') {
                    row.code = input.value;
                    const match = modelByCode.get(input.value.trim().toLowerCase());
                    if (match) applyModelToRow(row, match);
                } else if (field === 'style') {
                    row.style = input.value;
                    const match = modelByName.get(input.value.trim().toLowerCase());
                    if (match) applyModelToRow(row, match);
                } else if (field === 'color') {
                    row.color = input.value;
                } else if (field.startsWith('size_')) {
                    const sz = field.replace('size_', '');
                    row.sizes[sz] = Math.max(0, Number(input.value || 0));
                } else if (field === 'consumption') {
                    row.consumption = input.value;
                } else if (field === 'priceOverride') {
                    const formatted = formatMoneyLive(input.value);
                    if (input.value !== formatted) input.value = formatted;
                    row.priceOverride = input.value;
                } else if (field === 'customerPoRef') {
                    row.customerPoRef = input.value;
                } else if (field === 'shipDate') {
                    row.shipDate = input.value;
                    const asapBtn = tr.querySelector('[data-toggle-asap]');
                    if (asapBtn && input.value) asapBtn.classList.remove('active');
                } else if (field === 'cancelDate') {
                    row.cancelDate = input.value;
                }

                updateRowComputedCells(row);
                scheduleRowSave(localId);
            });

            input.addEventListener('change', () => {
                if (field === 'shipDate' || field === 'cancelDate') {
                    const found = findRow(localId);
                    if (!found) return;
                    found.row[field] = input.value;
                    if (field === 'shipDate' && input.value) {
                        const asapBtn = tr.querySelector('[data-toggle-asap]');
                        if (asapBtn) asapBtn.classList.remove('active');
                    }
                    scheduleRowSave(localId);
                }
            });

            input.addEventListener('keydown', (e) => handleGridKeydown(e, bodyEl, tr, field));
        });
    }

    function handleGridKeydown(e, bodyEl, tr, field) {
        const allRows = Array.from(bodyEl.querySelectorAll('tr[data-row-id]'));
        const rowIndex = allRows.indexOf(tr);
        const inputsInRow = Array.from(tr.querySelectorAll('.pos-grid-cell-input')).filter((el) => el.offsetParent !== null);
        const colIndex = inputsInRow.indexOf(e.target);

        if (e.key === 'Enter' || e.key === 'ArrowDown') {
            if (e.key === 'Enter') e.preventDefault();
            const nextRow = allRows[rowIndex + 1];
            if (nextRow) {
                nextRow.querySelector(`[data-field="${field}"]`)?.focus();
            } else if (e.key === 'Enter') {
                const groupCard = tr.closest('[data-group-id]');
                const groupId = groupCard?.dataset.groupId;
                const grp = groups.find((g) => g.id === groupId);
                if (grp && !readOnly) {
                    const newRow = createEmptyRow();
                    grp.rows.push(newRow);
                    renderInputGrid(bodyEl);
                    bodyEl.querySelector(`tr[data-row-id="${newRow.localId}"] [data-field="code"]`)?.focus();
                }
            }
        } else if (e.key === 'ArrowUp' && rowIndex > 0) {
            allRows[rowIndex - 1].querySelector(`[data-field="${field}"]`)?.focus();
        } else if (e.key === 'ArrowRight' && e.ctrlKey && colIndex < inputsInRow.length - 1) {
            e.preventDefault();
            inputsInRow[colIndex + 1].focus();
        } else if (e.key === 'ArrowLeft' && e.ctrlKey && colIndex > 0) {
            e.preventDefault();
            inputsInRow[colIndex - 1].focus();
        }
    }

    async function renderFabricTab(bodyEl) {
        const recap = await invokeCmd('get_fabric_recap', { orderId });
        bodyEl.innerHTML = `
            <div class="card-solid p-3">
                <div class="d-flex flex-wrap justify-content-between align-items-center gap-2 mb-3">
                    <div>
                        <h2 class="h6 fw-bold mb-0">Rekap Kebutuhan Kain</h2>
                        <div class="small fw-semibold text-secondary">Qty: ${recap.grand_total_pcs} pcs | Kain: ${escapeHtml(formatMeter(recap.grand_total_meters))} | Amount: ${escapeHtml(formatRupiah(recap.grand_total_material_cost))}</div>
                    </div>
                    <div class="d-flex gap-2">
                        <button type="button" class="btn btn-light btn-sm" id="copy-wa-fabric">Salin Teks WA</button>
                        <button type="button" class="btn btn-primary btn-sm" id="exp-recap-xlsx">Unduh Excel</button>
                    </div>
                </div>
                <div class="table-responsive">
                    <table class="table align-middle mb-0">
                        <thead>
                            <tr>
                                <th>Bahan Kain</th>
                                <th>Warna</th>
                                <th>Price (Rp.)</th>
                                <th>Qty</th>
                                <th>Kebutuhan (m)</th>
                                <th>Amount (Rp.)</th>
                            </tr>
                        </thead>
                        <tbody>
                            ${recap.lines.length === 0 ? '<tr><td colspan="6" class="text-center text-secondary py-3 fw-bold">Belum ada kebutuhan kain</td></tr>' : recap.lines.map((l) => `
                                <tr>
                                    <td class="fw-semibold">${escapeHtml(l.material_name)}</td>
                                    <td>${escapeHtml(l.color)}</td>
                                    <td>${escapeHtml(formatRupiah(l.price_per_meter))}</td>
                                    <td>${l.total_pcs}</td>
                                    <td class="fw-bold">${escapeHtml(formatMeter(l.total_meters))}</td>
                                    <td class="fw-semibold">${escapeHtml(formatRupiah(l.total_material_cost))}</td>
                                </tr>
                            `).join('')}
                        </tbody>
                    </table>
                </div>
            </div>
        `;

        document.getElementById('exp-recap-xlsx').addEventListener('click', () => exportWithToast('export_fabric_recap_excel_dialog', { orderId }));
        document.getElementById('copy-wa-fabric').addEventListener('click', async () => {
            const lines = recap.lines.map((l) => `${l.material_name} (${l.color}): ${formatMeter(l.total_meters)} (${l.total_pcs} pcs)`);
            const text = `Rekap Kain ${recap.order.po_number} (${recap.order.customer_name})\n` + lines.join('\n') + `\nTotal: ${formatMeter(recap.grand_total_meters)}`;
            await navigator.clipboard.writeText(text);
            showToast('Teks rekap kain disalin');
        });
    }

    async function renderCostTab(bodyEl) {
        const costDetail = await invokeCmd('get_cost_detail', { orderId });
        bodyEl.innerHTML = `
            <div class="card-solid p-3">
                <div class="d-flex flex-wrap justify-content-between align-items-center gap-2 mb-3">
                    <h2 class="h6 fw-bold mb-0">Rincian Biaya</h2>
                    <div class="d-flex gap-2">
                        <button type="button" class="btn btn-light btn-sm" id="copy-wa-cost">Salin Teks WA</button>
                        <button type="button" class="btn btn-primary btn-sm" id="exp-cost-xlsx">Unduh Excel</button>
                        <button type="button" class="btn btn-outline-danger btn-sm" id="exp-cost-pdf">Unduh Invoice PDF</button>
                    </div>
                </div>
                <div class="d-flex flex-column gap-3">
                    ${costDetail.items.map((block) => `
                        <div class="nb-row-divider">
                            <div class="d-flex justify-content-between align-items-center flex-wrap gap-2 mb-2">
                                <div class="fw-bold">${escapeHtml(block.item.model_name_snapshot)} (${escapeHtml(block.item.model_code_snapshot)}) | ${escapeHtml(block.item.color)}</div>
                                <div class="nb-amount-text">Qty: ${block.item.total_pcs} pcs | ${escapeHtml(formatRupiah(block.item.line_total))}</div>
                            </div>
                            <div class="table-responsive">
                                <table class="table table-sm mb-0">
                                    <thead>
                                        <tr>
                                            <th>Komponen</th>
                                            <th>Price (Rp.)</th>
                                            <th>Amount (Rp.)</th>
                                        </tr>
                                    </thead>
                                    <tbody>
                                        ${block.materials.map((m) => `
                                            <tr>
                                                <td>${escapeHtml(m.material_name)} (${escapeHtml(formatDecimalInput(m.consumption_per_pcs))} ${escapeHtml(m.unit)})</td>
                                                <td>${escapeHtml(formatRupiah(m.cost_per_pcs))}</td>
                                                <td>${escapeHtml(formatRupiah(m.total_material_cost))}</td>
                                            </tr>
                                        `).join('')}
                                        ${block.costs.map((c) => `
                                            <tr>
                                                <td>${escapeHtml(c.component_name)}</td>
                                                <td>${escapeHtml(formatRupiah(c.cost_per_pcs))}</td>
                                                <td>${escapeHtml(formatRupiah(c.total_component_cost))}</td>
                                            </tr>
                                        `).join('')}
                                    </tbody>
                                </table>
                            </div>
                        </div>
                    `).join('')}
                </div>
            </div>
        `;

        document.getElementById('exp-cost-xlsx').addEventListener('click', () => exportWithToast('export_cost_detail_excel_dialog', { orderId }));
        document.getElementById('exp-cost-pdf').addEventListener('click', () => exportWithToast('export_cost_detail_pdf_dialog', { orderId }));
        document.getElementById('copy-wa-cost').addEventListener('click', async () => {
            const lines = costDetail.items.map((b) => `${b.item.model_name_snapshot} (${b.item.color}): ${b.item.total_pcs} pcs x ${formatRupiah(b.item.unit_price)} = ${formatRupiah(b.item.line_total)}`);
            const text = `Rincian ${costDetail.order.po_number} (${costDetail.order.customer_name})\n` + lines.join('\n') + `\nTotal Amount: ${formatRupiah(costDetail.order.total_amount)}`;
            await navigator.clipboard.writeText(text);
            showToast('Teks rincian disalin');
        });
    }

    async function handleSaveDraft() {
        if (readOnly) return;
        const btn = document.getElementById('po-save-draft-btn');
        if (btn) btn.disabled = true;
        try {
            const targetOrderId = await ensureOrderExists();
            if (!targetOrderId) return;
            await saveHeaderAuto();
            await flushPendingChanges();
            for (const group of groups) {
                for (const row of group.rows) {
                    const { qty } = computeRowNumbers(row);
                    const isBlank = !row.garmentModelId && !row.color.trim() && qty === 0;
                    if (!isBlank && row.rowStatus !== 'saved') {
                        await persistRow(row.localId);
                    }
                }
            }
            const statusEl = document.getElementById('po-status-badge');
            if (statusEl && orderDetail) {
                statusEl.className = 'badge text-bg-secondary';
                statusEl.textContent = 'Draft';
            }
            if (hasPartialRows()) {
                setSaveState('pending');
                showToast('Draft PO disimpan, namun masih ada baris yang belum lengkap', 'warning');
            } else {
                headerDirty = false;
                setSaveState('saved');
                showToast('Draft PO disimpan di PO Berjalan');
            }
        } catch (err) {
            setSaveState('error');
            showToast(String(err), 'danger');
        } finally {
            if (btn) btn.disabled = false;
        }
    }

    async function handleReopen() {
        const ok = await confirmDialog({
            title: 'Buka Kembali PO',
            body: `PO ${orderDetail.order.po_number} akan dibuka kembali dan dipindahkan ke PO Berjalan agar dapat diedit`,
            confirmText: 'Buka Kembali',
            confirmClass: 'btn-primary',
        });
        if (!ok) return;
        try {
            orderDetail = await invokeCmd('reopen_order', { orderId });
            readOnly = false;
            hydrateGroupsFromOrder();
            showToast('PO dibuka kembali di PO Berjalan');
            await renderShell();
        } catch (err) {
            showToast(String(err), 'danger');
        }
    }

    async function handleDuplicate() {
        await flushPendingChanges();
        try {
            const dup = await invokeCmd('duplicate_order', { orderId });
            showToast(`PO diduplikat menjadi ${dup.order.po_number}`);
            ctx.openPoWizard(dup.order.id, 1, false);
        } catch (err) {
            showToast(String(err), 'danger');
        }
    }

    async function handleDelete() {
        const ok = await confirmDialog({
            title: 'Hapus PO',
            body: `Hapus PO ${orderDetail.order.po_number} secara permanen`,
            confirmText: 'Hapus',
            confirmClass: 'btn-danger',
        });
        if (!ok) return;
        try {
            await invokeCmd('delete_order', { orderId });
            showToast('PO dihapus');
            ctx.navigate('active_po');
        } catch (err) {
            showToast(String(err), 'danger');
        }
    }

    hydrateGroupsFromOrder();
    await renderShell();
}

async function exportWithToast(cmd, args) {
    try {
        const savedPath = await invokeCmd(cmd, args);
        if (savedPath) showToast('File berhasil disimpan');
    } catch (err) {
        showToast(String(err), 'danger');
    }
}
