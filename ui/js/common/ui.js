import { escapeHtml } from './format.js';

export function showToast(message, variant = 'success', options = {}) {
    const container = document.getElementById('toast-container');
    if (!container) return;

    const { actionLabel = null, onAction = null, delay = 3200 } = options;
    const bg = variant === 'danger' ? 'text-bg-danger' : 'text-bg-success';
    const el = document.createElement('div');
    el.className = `toast align-items-center ${bg} border-0`;
    el.setAttribute('role', 'alert');
    el.innerHTML = `
        <div class="d-flex align-items-center justify-content-between">
            <div class="toast-body fw-bold d-flex align-items-center flex-wrap gap-1">
                <span>${escapeHtml(message)}</span>
                ${actionLabel ? `<button type="button" class="toast-undo-btn" data-toast-action>${escapeHtml(actionLabel)}</button>` : ''}
            </div>
            <button type="button" class="btn-close me-2" data-bs-dismiss="toast" aria-label="Tutup"></button>
        </div>
    `;
    container.appendChild(el);
    const toast = new bootstrap.Toast(el, { delay });
    const actionBtn = el.querySelector('[data-toast-action]');
    if (actionBtn && typeof onAction === 'function') {
        actionBtn.addEventListener('click', () => {
            onAction();
            toast.hide();
        });
    }
    el.addEventListener('hidden.bs.toast', () => el.remove());
    toast.show();
}

export function confirmDialog({ title, body, confirmText = 'Ya, Lanjutkan', confirmClass = 'btn-primary' }) {
    return new Promise((resolve) => {
        const modalEl = document.getElementById('globalConfirmModal');
        document.getElementById('globalConfirmTitle').textContent = title;
        document.getElementById('globalConfirmBody').textContent = body;
        const okBtn = document.getElementById('globalConfirmOkBtn');
        okBtn.textContent = confirmText;
        okBtn.className = `btn ${confirmClass}`;

        const modal = bootstrap.Modal.getOrCreateInstance(modalEl);
        let settled = false;

        const onConfirm = () => {
            settled = true;
            cleanup();
            modal.hide();
            resolve(true);
        };
        const onHide = () => {
            if (!settled) {
                cleanup();
                resolve(false);
            }
        };
        const cleanup = () => {
            okBtn.removeEventListener('click', onConfirm);
            modalEl.removeEventListener('hidden.bs.modal', onHide);
        };

        okBtn.addEventListener('click', onConfirm);
        modalEl.addEventListener('hidden.bs.modal', onHide);
        modal.show();
    });
}

export function renderSkeleton(variant = 'list') {
    if (variant === 'table') {
        return `
            <div class="card-solid p-3 mb-3">
                <div class="skeleton-block skeleton-title mb-3 skeleton-w-38"></div>
                <div class="row g-2">
                    <div class="col-12 col-md-4"><div class="skeleton-block skeleton-input"></div></div>
                    <div class="col-12 col-md-4"><div class="skeleton-block skeleton-input"></div></div>
                    <div class="col-6 col-md-2"><div class="skeleton-block skeleton-input"></div></div>
                    <div class="col-6 col-md-2"><div class="skeleton-block skeleton-input"></div></div>
                </div>
            </div>
            <div class="d-flex gap-2 mb-3">
                <div class="skeleton-block skeleton-tab"></div>
                <div class="skeleton-block skeleton-tab"></div>
                <div class="skeleton-block skeleton-tab"></div>
            </div>
            <div class="card-solid p-3 d-flex flex-column gap-2">
                <div class="skeleton-block skeleton-table-row"></div>
                <div class="skeleton-block skeleton-table-row"></div>
                <div class="skeleton-block skeleton-table-row"></div>
                <div class="skeleton-block skeleton-table-row"></div>
            </div>
        `;
    }

    return `
        <div class="skeleton-block skeleton-title mb-3 skeleton-w-30"></div>
        <div class="card-solid p-3 mb-3">
            <div class="skeleton-block skeleton-input-lg"></div>
        </div>
        <div class="d-flex flex-column gap-2">
            <div class="skeleton-block skeleton-card"></div>
            <div class="skeleton-block skeleton-card"></div>
            <div class="skeleton-block skeleton-card"></div>
        </div>
    `;
}
