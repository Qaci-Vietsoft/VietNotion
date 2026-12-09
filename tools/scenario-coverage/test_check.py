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
