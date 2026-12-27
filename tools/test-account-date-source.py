"""Account date display transform: no provider, UI, real account or full renderer runs."""
import importlib.util
from pathlib import Path
import unittest

ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location("profile_i18n", ROOT / "toolbox" / "i18n_multi.py")
mod = importlib.util.module_from_spec(spec)
spec.loader.exec_module(mod)
LEGACY = (ROOT / "tools" / "fixtures" / "ui-account-date-legacy.js").read_text("utf-8").strip()
OLD = 'return new Date(local).toLocaleDateString(lang === "zh" ? "zh-CN" : "vi-VN");'
NEW = 'return new Date(local).toLocaleDateString(typeof globalThis.__SP_LOC === "function" ? globalThis.__SP_LOC(lang) : lang === "zh" ? "zh-CN" : "vi-VN");'


class AccountDateMigrationTest(unittest.TestCase):
    def test_unrelated_identical_return_before_and_after_stay_byte_identical(self):
        for nl in ("\n", "\r\n"):
            with self.subTest(nl=repr(nl)):
                head = "function unrelatedOne(local, lang) {" + nl + "  " + OLD + nl + "}" + nl
                tail = nl + "function unrelatedTwo(local,lang) {" + OLD + "}"
                legacy = LEGACY.replace("\n", nl)
                expected = head + legacy.replace(OLD, NEW) + tail
                result = mod._upgrade_account_date_locale(head + legacy + tail)
                self.assertEqual(result, expected)
                self.assertEqual(mod._upgrade_account_date_locale(result), result)

    def test_unrelated_without_account_formatter_is_unchanged(self):
        text = "function OnlyOther(local,lang) {" + OLD + "}"
        self.assertEqual(mod._upgrade_account_date_locale(text), text)

    def test_unknown_duplicate_or_truncated_formatter_fails_closed(self):
        for body in (LEGACY.replace("Date.parse(value)", "value"), LEGACY + "\n" + LEGACY, "function accountDate(value, lang) {"):
            with self.subTest(case=body[:30]), self.assertRaisesRegex(ValueError, "Unrecognized"):
                mod._upgrade_account_date_locale(body)


    def test_known_prior_migration_preserves_legacy_marker_and_gets_a_standalone_fallback(self):
        # Older already-localized renderers carried the dictionary marker without __SP_LOC.
        marker = "globalThis.__SP_EN={};"
        prior = LEGACY.replace(OLD, 'return new Date(local).toLocaleDateString(globalThis.__SP_LOC(lang));')
        guarded = LEGACY.replace(OLD, 'return new Date(local).toLocaleDateString(typeof globalThis.__SP_LOC === "function" ? globalThis.__SP_LOC(lang) : lang === "zh" ? "zh-CN" : "vi-VN");')
        for nl in ("\n", "\r\n"):
            expected = marker + nl + guarded.replace("\n", nl)
            for known in (LEGACY, prior):
                source = marker + nl + known.replace("\n", nl)
                self.assertEqual(mod._upgrade_account_date_locale(source), expected)
            self.assertEqual(mod._upgrade_account_date_locale(expected), expected)


if __name__ == "__main__":
    unittest.main()
