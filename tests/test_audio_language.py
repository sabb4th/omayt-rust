"""Exercise language selection with yt-dlp's real format selector."""
import ast
from pathlib import Path
import sys
import unittest

sys.path.insert(0, "/usr/bin/yt-dlp")
import yt_dlp

tree = ast.parse((Path(__file__).resolve().parents[1] / "omayt").read_text())
helper = next(n for n in tree.body if isinstance(n, ast.FunctionDef) and n.name == "_prefer_portuguese_audio")
namespace = {}
exec(compile(ast.Module(body=[helper], type_ignores=[]), "omayt", "exec"), namespace)


class AudioLanguage(unittest.TestCase):
    def select(self, lang, languages):
        namespace["APP_LANG"] = lang
        fmt = namespace["_prefer_portuguese_audio"]("bestaudio/best")
        formats = [
            dict(format_id=str(i), url=f"https://example.com/{i}", ext="m4a",
                 acodec="aac", vcodec="none", language=language, abr=128 + i)
            for i, language in enumerate(languages)
        ]
        with yt_dlp.YoutubeDL({"quiet": True}) as ydl:
            selected = list(ydl.build_format_selector(fmt)({
                "formats": formats, "has_merged_format": False, "incomplete_formats": False,
            }))
        return selected[0]["language"]

    def test_portuguese_variants(self):
        for language in ("pt", "pt-BR", "pt-PT"):
            with self.subTest(language=language):
                self.assertEqual(self.select("pt", [language, "en"]), language)

    def test_missing_portuguese_falls_back(self):
        self.assertEqual(self.select("pt", ["fr", "en"]), "en")

    def test_other_ui_languages_keep_default(self):
        for language in ("en", "fr"):
            self.assertEqual(self.select(language, ["pt-BR", "en"]), "en")
