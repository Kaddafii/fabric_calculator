import { invokeCmd } from './common/api.js';
import { renderSkeleton, showToast } from './common/ui.js';
import { renderActivePo } from './pages/active_po.js';
import { renderHistory } from './pages/history.js';
import { renderMaterialsCosts } from './pages/materials_costs.js';
import { renderModels } from './pages/models.js';
import { renderPoWizard } from './pages/po_wizard.js';
import { renderSettings } from './pages/settings.js';

const MENU_ITEMS = [
    { id: 'active_po', label: 'PO Berjalan', shortLabel: 'Berjalan', icon: 'bi-clipboard' },
    { id: 'history', label: 'Riwayat', shortLabel: 'Riwayat', icon: 'bi-clock-history' },
    { id: 'models', label: 'Model Baju', shortLabel: 'Model', icon: 'bi-scissors' },
    { id: 'materials_costs', label: 'Bahan & Biaya', shortLabel: 'Bahan', icon: 'bi-box-seam' },
    { id: 'settings', label: 'Pengaturan', shortLabel: 'Setelan', icon: 'bi-gear' },
];

let currentPage = 'active_po';

const ctx = {
    navigate(pageId) {
        currentPage = pageId;
        renderNav();
        renderPage(pageId);
    },
    openNewPoWizard() {
        currentPage = 'active_po';
        renderNav();
        const root = document.getElementById('page-root');
        root.innerHTML = renderSkeleton('table');
        renderPoWizard(root, ctx, { orderId: null, readOnly: false });
    },
    openPoWizard(orderId, _step = 1, readOnly = false) {
        currentPage = readOnly ? 'history' : 'active_po';
        renderNav();
        const root = document.getElementById('page-root');
        root.innerHTML = renderSkeleton('table');
        renderPoWizard(root, ctx, { orderId, readOnly });
    },
};

function renderNav() {
    const desktopNav = document.getElementById('desktop-nav');
    desktopNav.innerHTML = MENU_ITEMS.map((item) => `
        <button type="button" class="nav-item-link ${item.id === currentPage ? 'active' : ''}" data-nav="${item.id}">
            <i class="bi ${item.icon}" aria-hidden="true"></i>
            <span>${item.label}</span>
        </button>
    `).join('');

    const bottomNav = document.getElementById('mobile-bottom-nav');
    bottomNav.innerHTML = MENU_ITEMS.map((item) => `
        <button type="button" class="bottom-nav-btn ${item.id === currentPage ? 'active' : ''}" data-nav="${item.id}">
            <i class="bi ${item.icon} fs-5" aria-hidden="true"></i>
            <span>${item.shortLabel}</span>
        </button>
    `).join('');

    document.querySelectorAll('[data-nav]').forEach((btn) => {
        btn.addEventListener('click', () => ctx.navigate(btn.dataset.nav));
    });

    const activeItem = MENU_ITEMS.find((m) => m.id === currentPage);
    document.getElementById('mobile-page-title').textContent = activeItem?.label || 'Denbagus Collection';
}

async function renderPage(pageId) {
    const root = document.getElementById('page-root');
    root.innerHTML = renderSkeleton('list');
    try {
        if (pageId === 'active_po') await renderActivePo(root, ctx);
        else if (pageId === 'history') await renderHistory(root, ctx);
        else if (pageId === 'models') await renderModels(root, ctx);
        else if (pageId === 'materials_costs') await renderMaterialsCosts(root, ctx);
        else if (pageId === 'settings') await renderSettings(root, ctx);
    } catch (err) {
        showToast(String(err), 'danger');
    }
}

document.addEventListener('DOMContentLoaded', async () => {
    document.getElementById('mobile-quick-po-btn')?.addEventListener('click', () => ctx.openNewPoWizard());
    try {
        const settings = await invokeCmd('get_settings');
        document.getElementById('sidebar-business-name').textContent = settings.business_name;
    } catch {
        // Abaikan jika pratinjau browser non-Tauri
    }
    ctx.navigate('active_po');
});
