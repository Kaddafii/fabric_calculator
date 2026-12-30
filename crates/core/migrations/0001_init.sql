CREATE TABLE IF NOT EXISTS materials (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    price_per_meter TEXT NOT NULL,
    unit TEXT NOT NULL DEFAULT 'm',
    is_demo INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now')),
    CONSTRAINT uq_materials_name UNIQUE (name),
    CONSTRAINT chk_materials_is_demo CHECK (is_demo IN (0, 1))
);

CREATE TABLE IF NOT EXISTS cost_components (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    calculation_type TEXT NOT NULL,
    default_value TEXT NOT NULL,
    default_quantity TEXT NOT NULL DEFAULT '1.0000',
    show_in_customer_detail INTEGER NOT NULL DEFAULT 1,
    sort_order INTEGER NOT NULL DEFAULT 0,
    is_demo INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now')),
    CONSTRAINT uq_cost_components_name UNIQUE (name),
    CONSTRAINT chk_cost_components_type CHECK (calculation_type IN ('per_pcs', 'per_unit', 'percentage')),
    CONSTRAINT chk_cost_components_show CHECK (show_in_customer_detail IN (0, 1)),
    CONSTRAINT chk_cost_components_is_demo CHECK (is_demo IN (0, 1))
);

CREATE TABLE IF NOT EXISTS garment_models (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    code TEXT NOT NULL,
    name TEXT NOT NULL,
    category TEXT NOT NULL DEFAULT 'Umum',
    selling_price TEXT NULL,
    calculated_price TEXT NOT NULL DEFAULT '0.00',
    is_demo INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now')),
    CONSTRAINT uq_garment_models_code UNIQUE (code),
    CONSTRAINT chk_garment_models_is_demo CHECK (is_demo IN (0, 1))
);

CREATE TABLE IF NOT EXISTS garment_model_materials (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    garment_model_id INTEGER NOT NULL,
    material_id INTEGER NOT NULL,
    consumption_per_pcs TEXT NOT NULL,
    sort_order INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now')),
    CONSTRAINT uq_garment_model_materials UNIQUE (garment_model_id, material_id),
    CONSTRAINT fk_garment_model_materials_model FOREIGN KEY (garment_model_id)
        REFERENCES garment_models(id) ON DELETE CASCADE ON UPDATE CASCADE,
    CONSTRAINT fk_garment_model_materials_material FOREIGN KEY (material_id)
        REFERENCES materials(id) ON DELETE RESTRICT ON UPDATE CASCADE
);

CREATE TABLE IF NOT EXISTS garment_model_costs (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    garment_model_id INTEGER NOT NULL,
    cost_component_id INTEGER NOT NULL,
    value TEXT NOT NULL,
    quantity TEXT NOT NULL DEFAULT '1.0000',
    show_in_customer_detail INTEGER NOT NULL DEFAULT 1,
    sort_order INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now')),
    CONSTRAINT uq_garment_model_costs UNIQUE (garment_model_id, cost_component_id),
    CONSTRAINT chk_garment_model_costs_show CHECK (show_in_customer_detail IN (0, 1)),
    CONSTRAINT fk_garment_model_costs_model FOREIGN KEY (garment_model_id)
        REFERENCES garment_models(id) ON DELETE CASCADE ON UPDATE CASCADE,
    CONSTRAINT fk_garment_model_costs_component FOREIGN KEY (cost_component_id)
        REFERENCES cost_components(id) ON DELETE RESTRICT ON UPDATE CASCADE
);

CREATE TABLE IF NOT EXISTS orders (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    po_number TEXT NOT NULL,
    customer_name TEXT NOT NULL,
    order_date TEXT NOT NULL,
    delivery_date TEXT NULL,
    status TEXT NOT NULL DEFAULT 'draft',
    completed_at TEXT NULL,
    total_pcs INTEGER NOT NULL DEFAULT 0,
    total_material_cost TEXT NOT NULL DEFAULT '0.00',
    total_amount TEXT NOT NULL DEFAULT '0.00',
    notes TEXT NULL,
    is_demo INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now')),
    CONSTRAINT uq_orders_po_number UNIQUE (po_number),
    CONSTRAINT chk_orders_status CHECK (status IN ('draft', 'completed')),
    CONSTRAINT chk_orders_is_demo CHECK (is_demo IN (0, 1))
);

CREATE INDEX IF NOT EXISTS idx_orders_status_order_date ON orders (status, order_date);
CREATE INDEX IF NOT EXISTS idx_orders_completed_at ON orders (completed_at);
CREATE INDEX IF NOT EXISTS idx_orders_customer_name ON orders (customer_name);

CREATE TABLE IF NOT EXISTS order_items (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    order_id INTEGER NOT NULL,
    garment_model_id INTEGER NOT NULL,
    model_code_snapshot TEXT NOT NULL,
    model_name_snapshot TEXT NOT NULL,
    primary_material_name TEXT NULL,
    konsum_override TEXT NULL,
    color TEXT NOT NULL,
    po_group TEXT NULL,
    customer_po_reference TEXT NULL,
    ship_date TEXT NULL,
    cancel_date TEXT NULL,
    qty_xs INTEGER NOT NULL DEFAULT 0,
    qty_s INTEGER NOT NULL DEFAULT 0,
    qty_m INTEGER NOT NULL DEFAULT 0,
    qty_l INTEGER NOT NULL DEFAULT 0,
    qty_xl INTEGER NOT NULL DEFAULT 0,
    qty_xxl INTEGER NOT NULL DEFAULT 0,
    qty_os INTEGER NOT NULL DEFAULT 0,
    total_pcs INTEGER NOT NULL,
    material_cost_per_pcs TEXT NOT NULL DEFAULT '0.00',
    nominal_cost_per_pcs TEXT NOT NULL DEFAULT '0.00',
    subtotal_per_pcs TEXT NOT NULL DEFAULT '0.00',
    percentage_cost_per_pcs TEXT NOT NULL DEFAULT '0.00',
    calculated_price_per_pcs TEXT NOT NULL DEFAULT '0.00',
    selling_price_override TEXT NULL,
    unit_price TEXT NOT NULL,
    line_total TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now')),
    CONSTRAINT chk_order_items_total_pcs_positive CHECK (total_pcs > 0),
    CONSTRAINT fk_order_items_order_id FOREIGN KEY (order_id)
        REFERENCES orders(id) ON DELETE RESTRICT ON UPDATE CASCADE,
    CONSTRAINT fk_order_items_garment_model_id FOREIGN KEY (garment_model_id)
        REFERENCES garment_models(id) ON DELETE RESTRICT ON UPDATE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_order_items_order_id_color ON order_items (order_id, color);

CREATE TABLE IF NOT EXISTS order_material_snapshots (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    order_id INTEGER NOT NULL,
    order_item_id INTEGER NOT NULL,
    material_id INTEGER NULL,
    material_name_snapshot TEXT NOT NULL,
    color_snapshot TEXT NOT NULL,
    unit_snapshot TEXT NOT NULL DEFAULT 'm',
    price_per_meter_snapshot TEXT NOT NULL,
    consumption_per_pcs_snapshot TEXT NOT NULL,
    total_pcs_snapshot INTEGER NOT NULL,
    total_meters TEXT NOT NULL,
    cost_per_pcs TEXT NOT NULL,
    total_material_cost TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now')),
    CONSTRAINT fk_order_mat_snap_order_id FOREIGN KEY (order_id)
        REFERENCES orders(id) ON DELETE RESTRICT ON UPDATE CASCADE,
    -- Snapshot adalah turunan langsung dari order_item saat item dihapus/diubah di PO berjalan
    CONSTRAINT fk_order_mat_snap_item_id FOREIGN KEY (order_item_id)
        REFERENCES order_items(id) ON DELETE CASCADE ON UPDATE CASCADE,
    CONSTRAINT fk_order_mat_snap_material_id FOREIGN KEY (material_id)
        REFERENCES materials(id) ON DELETE RESTRICT ON UPDATE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_order_mat_snap_order_id ON order_material_snapshots (order_id);

CREATE TABLE IF NOT EXISTS order_cost_snapshots (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    order_id INTEGER NOT NULL,
    order_item_id INTEGER NOT NULL,
    cost_component_id INTEGER NULL,
    component_name_snapshot TEXT NOT NULL,
    calculation_type_snapshot TEXT NOT NULL,
    value_snapshot TEXT NOT NULL,
    quantity_snapshot TEXT NOT NULL,
    cost_per_pcs TEXT NOT NULL,
    total_component_cost TEXT NOT NULL,
    show_in_customer_detail_snapshot INTEGER NOT NULL DEFAULT 1,
    sort_order_snapshot INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at TEXT NOT NULL DEFAULT (datetime('now')),
    CONSTRAINT chk_order_cost_snap_type CHECK (calculation_type_snapshot IN ('per_pcs', 'per_unit', 'percentage')),
    CONSTRAINT chk_order_cost_snap_show CHECK (show_in_customer_detail_snapshot IN (0, 1)),
    CONSTRAINT fk_order_cost_snap_order_id FOREIGN KEY (order_id)
        REFERENCES orders(id) ON DELETE RESTRICT ON UPDATE CASCADE,
    -- Snapshot adalah turunan langsung dari order_item saat item dihapus/diubah di PO berjalan
    CONSTRAINT fk_order_cost_snap_item_id FOREIGN KEY (order_item_id)
        REFERENCES order_items(id) ON DELETE CASCADE ON UPDATE CASCADE,
    CONSTRAINT fk_order_cost_snap_comp_id FOREIGN KEY (cost_component_id)
        REFERENCES cost_components(id) ON DELETE RESTRICT ON UPDATE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_order_cost_snap_order_id ON order_cost_snapshots (order_id);

CREATE TABLE IF NOT EXISTS app_settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL,
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);
