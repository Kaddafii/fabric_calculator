export function formatRupiah(value) {
    const num = Number(value ?? 0);
    if (!Number.isFinite(num)) return 'Rp. 0';
    return 'Rp. ' + num.toLocaleString('id-ID', {
        minimumFractionDigits: 0,
        maximumFractionDigits: 2,
    });
}

export function formatMeter(value) {
    const num = Number(value ?? 0);
    if (!Number.isFinite(num)) return '0 m';
    return num.toLocaleString('id-ID', {
        minimumFractionDigits: 0,
        maximumFractionDigits: 4,
    }) + ' m';
}

/**
 * Menghapus nol berlebih di belakang koma untuk tampilan qty/pemakaian/persen.
 * Contoh: "1.7000" -> "1,7", "1.0000" -> "1", "6.0000" -> "6", "10.00" -> "10".
 */
export function formatDecimalInput(raw) {
    if (raw === null || raw === undefined || String(raw).trim() === '') return '';
    const num = parseFlexNumber(raw);
    if (!Number.isFinite(num)) return String(raw);
    const trimmed = Number(num.toFixed(4)).toString();
    return trimmed.replace('.', ',');
}

/**
 * Memformat angka uang tanpa "Rp." dan tanpa ",00" berlebih, dengan titik ribuan Indonesia.
 * Contoh: "25000.00" -> "25.000", "200000" -> "200.000", "25000.50" -> "25.000,5".
 */
export function formatMoneyInput(raw) {
    if (raw === null || raw === undefined || String(raw).trim() === '') return '';
    const num = parseFlexNumber(raw);
    if (!Number.isFinite(num)) return '';
    if (num === 0) return '0';
    return num.toLocaleString('id-ID', {
        minimumFractionDigits: 0,
        maximumFractionDigits: 2,
    });
}

/**
 * Memformat teks saat pengguna mengetik angka harga secara langsung.
 * Contoh: "200000" -> "200.000", "25000,5" -> "25.000,5".
 */
export function formatMoneyLive(raw) {
    if (!raw) return '';
    let cleaned = String(raw).replace(/[^0-9,]/g, '');
    if (!cleaned) return '';

    const commaIdx = cleaned.indexOf(',');
    let intPart = commaIdx >= 0 ? cleaned.slice(0, commaIdx) : cleaned;
    const decPart = commaIdx >= 0 ? cleaned.slice(commaIdx + 1).replace(/,/g, '').slice(0, 2) : null;

    intPart = intPart.replace(/^0+(?=\d)/, '');
    const grouped = intPart.replace(/\B(?=(\d{3})+(?!\d))/g, '.');

    return decPart !== null ? `${grouped},${decPart}` : grouped;
}

export function attachMoneyAutoFormat(inputEl) {
    if (!inputEl) return;
    inputEl.addEventListener('input', () => {
        const formatted = formatMoneyLive(inputEl.value);
        if (inputEl.value !== formatted) {
            inputEl.value = formatted;
        }
    });
    inputEl.addEventListener('blur', () => {
        if (inputEl.value.trim() === '') return;
        inputEl.value = formatMoneyInput(inputEl.value);
    });
}

export function parseFlexNumber(raw) {
    if (raw === null || raw === undefined) return 0;
    let s = String(raw).trim().replace(/^rp\.?\s*/i, '').replace(/\s+/g, '');
    if (!s) return 0;
    if (s.includes('.') && s.includes(',')) {
        s = s.replace(/\./g, '').replace(',', '.');
    } else if (/^-?\d{1,3}(\.\d{3})+$/.test(s)) {
        s = s.replace(/\./g, '');
    } else {
        s = s.replace(',', '.');
    }
    const n = Number(s);
    return Number.isFinite(n) ? n : 0;
}

export function escapeHtml(str) {
    return String(str ?? '')
        .replace(/&/g, '&amp;')
        .replace(/</g, '&lt;')
        .replace(/>/g, '&gt;')
        .replace(/"/g, '&quot;')
        .replace(/'/g, '&#39;');
}

export function formatDateId(isoDate) {
    if (!isoDate) return '';
    if (String(isoDate).trim().toUpperCase() === 'ASAP') return 'ASAP';
    const parts = String(isoDate).slice(0, 10).split('-');
    if (parts.length !== 3) return isoDate;
    return `${parts[2]}/${parts[1]}/${parts[0]}`;
}
