-- Bảng dữ liệu: mỗi hàng là một trang con của trang bảng, nên quyền và thùng rác
-- đi theo cây trang đã có thay vì một hệ thống riêng.

-- Thứ tự chữ cái tiếng Việt do ICU quyết định. `deterministic = false` để hai cách
-- viết Unicode của cùng một chữ (tổ hợp và dựng sẵn) so sánh bằng nhau và nhóm lại
-- thành một, thay vì tách thành hai cụm.
CREATE COLLATION vn_vietnamese (provider = icu, locale = 'vi', deterministic = false);

CREATE TYPE db_column_kind AS ENUM ('text', 'number', 'checkbox', 'date', 'select');

CREATE TABLE db_tables (
    page_id bigint PRIMARY KEY REFERENCES pages ON DELETE CASCADE
);

CREATE TABLE db_columns (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    table_id bigint NOT NULL REFERENCES db_tables ON DELETE CASCADE,
    name text NOT NULL,
    kind db_column_kind NOT NULL,
    required boolean NOT NULL DEFAULT false,
    position integer NOT NULL,
    UNIQUE (table_id, name)
);
CREATE INDEX db_columns_table_idx ON db_columns (table_id, position);

-- Hàng không mang trạng thái thùng rác riêng: xóa một hàng là đưa trang của nó vào
-- thùng rác của cây trang (`pages.deleted_at`), nên chỉ có một nơi duy nhất quyết định
-- hàng nào còn hiện. Một trang hàng bị xóa qua tuyến đường của trang cũng biến khỏi
-- mọi chế độ xem, và khôi phục trang là khôi phục hàng cùng mọi giá trị cột.
CREATE TABLE db_rows (
    page_id bigint PRIMARY KEY REFERENCES pages ON DELETE CASCADE,
    table_id bigint NOT NULL REFERENCES db_tables ON DELETE CASCADE
);
CREATE INDEX db_rows_table_idx ON db_rows (table_id, page_id);

-- Không có hàng trong bảng này nghĩa là ô trống. Giá trị `false` của cột đánh dấu vẫn
-- là một hàng có `value = 'false'`, nhờ vậy ô trống khác với giá trị không.
CREATE TABLE db_cells (
    row_id bigint NOT NULL REFERENCES db_rows ON DELETE CASCADE,
    column_id bigint NOT NULL REFERENCES db_columns ON DELETE CASCADE,
    value jsonb NOT NULL,
    PRIMARY KEY (row_id, column_id),
    CHECK (jsonb_typeof(value) <> 'null')
);
CREATE INDEX db_cells_column_idx ON db_cells (column_id, row_id);

CREATE TABLE db_views (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    table_id bigint NOT NULL REFERENCES db_tables ON DELETE CASCADE,
    name text NOT NULL,
    kind text NOT NULL CHECK (kind IN ('table', 'kanban', 'list')),
    group_by bigint REFERENCES db_columns ON DELETE SET NULL,
    hidden_columns bigint[] NOT NULL DEFAULT '{}',
    column_order bigint[] NOT NULL DEFAULT '{}',
    filter jsonb,
    sorts jsonb NOT NULL DEFAULT '[]'::jsonb,
    -- Chế độ kanban không hiện được khi chưa có trường xếp nhóm.
    CONSTRAINT db_views_kanban_needs_group CHECK (kind <> 'kanban' OR group_by IS NOT NULL)
);
CREATE INDEX db_views_table_idx ON db_views (table_id, id);
