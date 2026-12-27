"""Test only the title-bar component transform, never full asset preparation."""
import importlib.util
from pathlib import Path
import unittest

ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location("titlebar_i18n", ROOT / "toolbox" / "i18n_multi.py")
mod = importlib.util.module_from_spec(spec)
spec.loader.exec_module(mod)


class LanguageSwitcherTest(unittest.TestCase):
    def test_new_renderer(self):
        for nl in ("\n", "\r\n"):
            with self.subTest(nl=repr(nl)):
                mark = "function TitleBar() {"
                out = mod._upgrade_language_switcher(mark, nl)
                self.assertEqual(out, mod.LANG_SWITCHER_COMPONENT.replace("\n", nl) + mark)

    def test_legacy_to_current_and_second_pass(self):
        for nl in ("\n", "\r\n"):
            with self.subTest(nl=repr(nl)):
                old = mod.LEGACY_LANG_SWITCHER_COMPONENT.strip().replace("\n", nl)
                new = mod.LANG_SWITCHER_COMPONENT.strip().replace("\n", nl)
                before, after = "/*A*/" + nl, nl + "function Other(){}"
                result = mod._upgrade_language_switcher(before + old + after, nl)
                self.assertEqual(result, before + new + after)
                self.assertEqual(mod._upgrade_language_switcher(result, nl), result)

    def test_unknown_duplicate_and_missing_anchor(self):
        for unexpected in ("function SpLangSwitcher() { changed(); }", mod.LANG_SWITCHER_COMPONENT * 2, "function Other() {}"):
            with self.subTest(input=unexpected[:30]), self.assertRaises(ValueError):
                mod._upgrade_language_switcher(unexpected,"\n")


if __name__ == "__main__":
    unittest.main()
