"""Test cho bộ sinh khóa của check.py. Chạy: uv run --with pytest pytest tools/scenario-coverage/"""

import importlib.util
import sys
from pathlib import Path

_SPEC = importlib.util.spec_from_file_location("check", Path(__file__).parent / "check.py")
check = importlib.util.module_from_spec(_SPEC)
sys.modules["check"] = check
_SPEC.loader.exec_module(check)


def test_strip_diacritics_basic_vowels():
    assert check.strip_diacritics("Chuyển trang vào chính trang con") == "Chuyen trang vao chinh trang con"


def test_strip_diacritics_handles_d_with_stroke():
    # "đ"/"Đ" không có phân rã NFD nên phải map tay.
    assert check.strip_diacritics("đức Độ") == "duc Do"


def test_slugify_lowercases_and_removes_diacritics():
    assert check.slugify("Chuyển trang vào chính trang con của nó") == "chuyen_trang_vao_chinh_trang_con_cua_no"


def test_slugify_handles_punctuation():
    assert check.slugify("Xóa trang có 3 trang con?!") == "xoa_trang_co_3_trang_con"


def test_slugify_collapses_repeated_separators():
    assert check.slugify("a   b---c") == "a_b_c"


def test_slugify_strips_leading_trailing_separators():
    assert check.slugify("  -tên tình huống- ") == "ten_tinh_huong"


def test_slugify_is_stable_across_unicode_forms():
    import unicodedata

    nfc = unicodedata.normalize("NFC", "Hà Nội")
    nfd = unicodedata.normalize("NFD", "Hà Nội")
    assert check.slugify(nfc) == check.slugify(nfd)


def test_scenario_key_joins_group_path_and_title():
    key = check.scenario_key("pages/page-tree", "Chuyển trang vào chính trang con của nó")
    assert key == "pages_page_tree__chuyen_trang_vao_chinh_trang_con_cua_no"


def test_scenario_key_group_path_hyphens_become_underscores():
    key = check.scenario_key("search-data/vietnamese-search", "Ưu tiên khớp đúng dấu")
    assert key == "search_data_vietnamese_search__uu_tien_khop_dung_dau"


def test_find_web_tests_reads_it_and_test_names(tmp_path):
    web = tmp_path / "web" / "src"
    web.mkdir(parents=True)
    (web / "blockInput.test.ts").write_text(
        'describe("nhóm", () => {\n'
        '  it("pages_block_input__chon_bang_ban_phim", () => {});\n'
        "  test('pages_block_input__go_ky_hieu_tieu_de', () => {});\n"
        "  it.skip(`pages_block_input__dan_mot_dong_chu_thuong`, () => {});\n"
        "});\n",
        encoding="utf-8",
    )
    names = {t.name for t in check.find_web_tests(tmp_path / "web")}
    assert names == {
        "pages_block_input__chon_bang_ban_phim",
        "pages_block_input__go_ky_hieu_tieu_de",
        "pages_block_input__dan_mot_dong_chu_thuong",
    }


def test_find_web_tests_ignores_non_test_files_and_dependencies(tmp_path):
    web = tmp_path / "web"
    (web / "src").mkdir(parents=True)
    (web / "node_modules" / "pkg").mkdir(parents=True)
    (web / "src" / "editor.ts").write_text('it("khong_phai_bai_kiem", () => {});', encoding="utf-8")
    (web / "node_modules" / "pkg" / "x.test.ts").write_text(
        'it("bai_kiem_cua_thu_vien", () => {});', encoding="utf-8"
    )
    assert check.find_web_tests(web) == []


def test_find_web_tests_returns_nothing_without_a_web_directory(tmp_path):
    assert check.find_web_tests(tmp_path / "khong-co") == []


def test_run_counts_a_web_test_as_coverage(tmp_path, capsys):
    specs = tmp_path / "specs" / "pages" / "block-input"
    specs.mkdir(parents=True)
    (specs / "spec.md").write_text(
        "#### Scenario: Chọn bằng bàn phím\n", encoding="utf-8"
    )
    web = tmp_path / "web"
    web.mkdir()
    (web / "a.test.ts").write_text(
        'it("pages_block_input__chon_bang_ban_phim", () => {});', encoding="utf-8"
    )
    code = check.run(tmp_path / "specs", tmp_path / "khong-co-rust", web, 0)
    assert code == 0
    assert "phủ 1/1 tình huống" in capsys.readouterr().out
