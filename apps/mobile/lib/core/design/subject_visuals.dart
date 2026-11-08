import 'package:flutter/material.dart';

import 'quira_tokens.dart';

/// A subject's visual identity: a strong glyph chip, a tinted card surface and
/// a deep text tone. These are presentation choices, not domain facts.
class SubjectVisual {
  const SubjectVisual({
    required this.strong,
    required this.onStrong,
    required this.soft,
    required this.deep,
    required this.glyph,
  });

  /// Glyph-chip background.
  final Color strong;

  /// Text/icon colour on [strong].
  final Color onStrong;

  /// Tinted card background.
  final Color soft;

  /// Deeper subject tone for small accents and secondary text.
  final Color deep;

  /// Short display-font mark, e.g. "Aa", "Σ", "H₂O".
  final String glyph;
}

SubjectVisual subjectVisual(String code) {
  return switch (code) {
    'ENG' => const SubjectVisual(
        strong: Color(0xFF54453A),
        onStrong: Color(0xFFFFF8EE),
        soft: Color(0xFFEADFD3),
        deep: Color(0xFF54453A),
        glyph: 'Aa',
      ),
    'MATH' => const SubjectVisual(
        strong: Color(0xFF3F73B5),
        onStrong: Color(0xFFFFFFFF),
        soft: Color(0xFFDCE8F5),
        deep: Color(0xFF2D5A94),
        glyph: 'Σ',
      ),
    'PHY' => const SubjectVisual(
        strong: Color(0xFFF26B3A),
        onStrong: Color(0xFF2A130A),
        soft: Color(0xFFFBE0D3),
        deep: Color(0xFFB8431B),
        glyph: 'Ω',
      ),
    'CHEM' => const SubjectVisual(
        strong: Color(0xFF9B4F96),
        onStrong: Color(0xFFFFFFFF),
        soft: Color(0xFFEFDDEE),
        deep: Color(0xFF7A3A76),
        glyph: 'H₂O',
      ),
    'BIO' => const SubjectVisual(
        strong: Color(0xFF3E9B5F),
        onStrong: Color(0xFF0D2416),
        soft: Color(0xFFD9EEDF),
        deep: Color(0xFF2B7347),
        glyph: 'ATP',
      ),
    'ECON' => const SubjectVisual(
        strong: Color(0xFFF2B233),
        onStrong: Color(0xFF2B1E05),
        soft: Color(0xFFFBEBC8),
        deep: Color(0xFF8A5A00),
        glyph: '₦',
      ),
    'GOVT' => const SubjectVisual(
        strong: Color(0xFF2F7F86),
        onStrong: Color(0xFFFFFFFF),
        soft: Color(0xFFD2EAEC),
        deep: Color(0xFF1F6168),
        glyph: '§',
      ),
    'LIT' => const SubjectVisual(
        strong: Color(0xFFD9577F),
        onStrong: Color(0xFF2A0A14),
        soft: Color(0xFFF9DCE5),
        deep: Color(0xFFA8335A),
        glyph: '“”',
      ),
    'COMM' => const SubjectVisual(
        strong: Color(0xFFA7C957),
        onStrong: Color(0xFF1E2A08),
        soft: Color(0xFFE7F0CC),
        deep: Color(0xFF556B0F),
        glyph: '%',
      ),
    // The remaining catalogue entries reuse the approved subject palette so
    // every exam list stays coherent without inventing new brand colours.
    'ACCT' => const SubjectVisual(
        strong: Color(0xFFF2B233),
        onStrong: Color(0xFF2B1E05),
        soft: Color(0xFFFBEBC8),
        deep: Color(0xFF8A5A00),
        glyph: 'Ac',
      ),
    'GEO' => const SubjectVisual(
        strong: Color(0xFF2F7F86),
        onStrong: Color(0xFFFFFFFF),
        soft: Color(0xFFD2EAEC),
        deep: Color(0xFF1F6168),
        glyph: 'G',
      ),
    'AGRIC' => const SubjectVisual(
        strong: Color(0xFF3E9B5F),
        onStrong: Color(0xFF0D2416),
        soft: Color(0xFFD9EEDF),
        deep: Color(0xFF2B7347),
        glyph: 'Ag',
      ),
    'COMP' => const SubjectVisual(
        strong: Color(0xFF3F73B5),
        onStrong: Color(0xFFFFFFFF),
        soft: Color(0xFFDCE8F5),
        deep: Color(0xFF2D5A94),
        glyph: '01',
      ),
    'HIST' => const SubjectVisual(
        strong: Color(0xFF54453A),
        onStrong: Color(0xFFFFF8EE),
        soft: Color(0xFFEADFD3),
        deep: Color(0xFF54453A),
        glyph: 'H',
      ),
    'CIVIC' => const SubjectVisual(
        strong: Color(0xFF2F7F86),
        onStrong: Color(0xFFFFFFFF),
        soft: Color(0xFFD2EAEC),
        deep: Color(0xFF1F6168),
        glyph: 'C',
      ),
    'FMATH' => const SubjectVisual(
        strong: Color(0xFF3F73B5),
        onStrong: Color(0xFFFFFFFF),
        soft: Color(0xFFDCE8F5),
        deep: Color(0xFF2D5A94),
        glyph: 'ƒ',
      ),
    'CRS' => const SubjectVisual(
        strong: Color(0xFF9B4F96),
        onStrong: Color(0xFFFFFFFF),
        soft: Color(0xFFEFDDEE),
        deep: Color(0xFF7A3A76),
        glyph: '†',
      ),
    'IRS' => const SubjectVisual(
        strong: Color(0xFF2F7F86),
        onStrong: Color(0xFFFFFFFF),
        soft: Color(0xFFD2EAEC),
        deep: Color(0xFF1F6168),
        glyph: 'IR',
      ),
    'FREN' => const SubjectVisual(
        strong: Color(0xFFD9577F),
        onStrong: Color(0xFF2A0A14),
        soft: Color(0xFFF9DCE5),
        deep: Color(0xFFA8335A),
        glyph: 'Fr',
      ),
    'ART' => const SubjectVisual(
        strong: Color(0xFFF26B3A),
        onStrong: Color(0xFF2A130A),
        soft: Color(0xFFFBE0D3),
        deep: Color(0xFFB8431B),
        glyph: 'A',
      ),
    'MUS' => const SubjectVisual(
        strong: Color(0xFF9B4F96),
        onStrong: Color(0xFFFFFFFF),
        soft: Color(0xFFEFDDEE),
        deep: Color(0xFF7A3A76),
        glyph: 'Mu',
      ),
    'HOME' => const SubjectVisual(
        strong: Color(0xFFF2B233),
        onStrong: Color(0xFF2B1E05),
        soft: Color(0xFFFBEBC8),
        deep: Color(0xFF8A5A00),
        glyph: 'HE',
      ),
    _ => const SubjectVisual(
        strong: QuiraColors.brown,
        onStrong: QuiraColors.onBrown,
        soft: QuiraColors.brownSoft,
        deep: QuiraColors.brown,
        glyph: '•',
      ),
  };
}
