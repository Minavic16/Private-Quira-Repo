import 'package:flutter/material.dart';

/// Quira's visual vocabulary.
///
/// These tokens are the single source of truth for the production interface.
/// Screen code should not invent colours, spacing or radii outside this file
/// (subject accents are the intentional exception, see `subject_visuals.dart`).
abstract final class QuiraColors {
  // Warm neutral foundation.
  static const Color canvas = Color(0xFFF5F2EC);
  static const Color canvasDeep = Color(0xFFEDE6DC);
  static const Color surface = Color(0xFFFFFCF7);
  static const Color surfaceRaised = Color(0xFFFFFFFF);
  static const Color surfaceSunken = Color(0xFFF1EBE3);
  static const Color line = Color(0xFFE5DDD1);
  static const Color lineStrong = Color(0xFFD4C7B8);

  // Ink.
  static const Color ink = Color(0xFF231D18);
  static const Color inkSecondary = Color(0xFF6F6358);
  static const Color inkMuted = Color(0xFF8C8176);
  static const Color inkFaint = Color(0xFFB2A79B);

  // Brand.
  static const Color brown = Color(0xFF54453A);
  static const Color brownDeep = Color(0xFF2F2620);
  static const Color brownMid = Color(0xFF6A594B);
  static const Color brownSoft = Color(0xFFEDE5DB);
  static const Color brownTint = Color(0xFFE2D6C8);
  static const Color onBrown = Color(0xFFFFF8EE);

  // Marigold: the single energetic accent. Primary actions, progress,
  // selection and the active navigation marker use it; espresso stays for
  // text and dark surfaces.
  static const Color accent = Color(0xFFF5A524);
  static const Color onAccent = Color(0xFF2B1E12);
  static const Color accentSoft = Color(0xFFFBE8C4);

  // Controlled supporting palette: used for subject accents and state only.
  static const Color clay = Color(0xFFB06046);
  static const Color claySoft = Color(0xFFF5E2D9);
  static const Color amber = Color(0xFFA6783B);
  static const Color amberSoft = Color(0xFFF6EAD6);
  static const Color sage = Color(0xFF5D7159);
  static const Color sageSoft = Color(0xFFE5EBDD);
  static const Color slate = Color(0xFF526B79);
  static const Color slateSoft = Color(0xFFE3EBEF);
  static const Color plum = Color(0xFF7A5B69);
  static const Color plumSoft = Color(0xFFF1E4EA);

  // Feedback.
  static const Color danger = Color(0xFFA84534);
  static const Color dangerSoft = Color(0xFFF8E4DF);
  static const Color success = Color(0xFF4E6A51);
  static const Color successSoft = Color(0xFFE6EDE0);

  // Immersive surfaces.
  static const Color night = Color(0xFF2F2620);
  static const Color nightRaised = Color(0xFF3B3128);
  static const Color onNight = Color(0xFFFFF8EE);
  static const Color onNightMuted = Color(0xFFCBBEAF);
  static const Color nightLine = Color(0xFF574A3E);
  static const Color nightAccent = Color(0xFFF5A524);

  static const Color transparent = Color(0x00000000);
}

abstract final class QuiraSpacing {
  static const double xxs = 4;
  static const double xs = 8;
  static const double sm = 12;
  static const double md = 16;
  static const double lg = 20;
  static const double xl = 24;
  static const double xxl = 32;
  static const double xxxl = 40;
  static const double huge = 56;
}

abstract final class QuiraRadius {
  static const double xs = 10;
  static const double sm = 14;
  static const double md = 18;
  static const double lg = 24;
  static const double xl = 30;
  static const double pill = 999;

  static const BorderRadius card = BorderRadius.all(Radius.circular(md));
  static const BorderRadius cardLarge = BorderRadius.all(Radius.circular(lg));
  static const BorderRadius hero = BorderRadius.all(Radius.circular(xl));
  static const BorderRadius field = BorderRadius.all(Radius.circular(18));
  static const BorderRadius button = BorderRadius.all(Radius.circular(sm));
}

abstract final class QuiraElevation {
  static const List<BoxShadow> flat = [];

  static const List<BoxShadow> soft = [
    BoxShadow(
      color: Color(0x0D30271F),
      blurRadius: 24,
      offset: Offset(0, 10),
    ),
  ];

  static const List<BoxShadow> card = [
    BoxShadow(
      color: Color(0x1430271F),
      blurRadius: 32,
      offset: Offset(0, 14),
    ),
    BoxShadow(
      color: Color(0x0A30271F),
      blurRadius: 4,
      offset: Offset(0, 1),
    ),
  ];

  static const List<BoxShadow> floating = [
    BoxShadow(
      color: Color(0x2430271F),
      blurRadius: 40,
      offset: Offset(0, 18),
    ),
    BoxShadow(
      color: Color(0x0F30271F),
      blurRadius: 6,
      offset: Offset(0, 2),
    ),
  ];
}

abstract final class QuiraMotion {
  static const Duration instant = Duration.zero;
  static const Duration fast = Duration(milliseconds: 140);
  static const Duration standard = Duration(milliseconds: 220);
  static const Duration emphasized = Duration(milliseconds: 380);
  static const Duration gentle = Duration(milliseconds: 620);

  static const Curve enter = Curves.easeOutCubic;
  static const Curve exit = Curves.easeInCubic;
  static const Curve move = Curves.easeInOutCubic;
  static const Curve settle = Curves.easeOutBack;

  /// Screens must call this before animating. It honours the platform's
  /// "remove animations" accessibility setting.
  static bool reduced(BuildContext context) {
    return MediaQuery.maybeDisableAnimationsOf(context) ?? false;
  }

  static Duration scaled(BuildContext context, Duration duration) {
    return reduced(context) ? Duration.zero : duration;
  }
}

abstract final class QuiraType {
  /// Onest carries all UI copy, labels, buttons and body text.
  static const String bodyFamily = 'Onest';

  /// Young Serif is reserved for page titles, exam names, big numbers and
  /// subject glyphs. It only exists in a 400 face, so it must never be asked
  /// for a synthetic bold.
  static const String displayFamily = 'YoungSerif';

  /// Compatibility alias: the UI family.
  static const String family = bodyFamily;

  static const List<String> bodyFallback = [
    'QuiraSymbols',
    'system-ui',
    'sans-serif',
  ];
  static const List<String> displayFallback = [
    'QuiraSymbols',
    'Georgia',
    'serif',
  ];

  static const List<FontVariation> _regular = [FontVariation('wght', 400)];
  static const List<FontVariation> _semibold = [FontVariation('wght', 600)];
  static const List<FontVariation> _bold = [FontVariation('wght', 700)];
  static const List<FontVariation> _display = [FontVariation('wght', 400)];

  static const TextStyle displayLarge = TextStyle(
    fontFamily: displayFamily,
    fontFamilyFallback: displayFallback,
    fontSize: 40,
    height: 1.04,
    fontWeight: FontWeight.w400,
    fontVariations: _display,
    letterSpacing: -0.40,
    color: QuiraColors.ink,
  );

  static const TextStyle displayMedium = TextStyle(
    fontFamily: displayFamily,
    fontFamilyFallback: displayFallback,
    fontSize: 32,
    height: 1.05,
    fontWeight: FontWeight.w400,
    fontVariations: _display,
    letterSpacing: -0.32,
    color: QuiraColors.ink,
  );

  static const TextStyle displaySmall = TextStyle(
    fontFamily: displayFamily,
    fontFamilyFallback: displayFallback,
    fontSize: 24,
    height: 1.05,
    fontWeight: FontWeight.w400,
    fontVariations: _display,
    letterSpacing: -0.24,
    color: QuiraColors.ink,
  );

  static const TextStyle headlineMedium = TextStyle(
    fontFamily: bodyFamily,
    fontFamilyFallback: bodyFallback,
    fontSize: 20,
    height: 1.25,
    fontWeight: FontWeight.w700,
    fontVariations: _bold,
    letterSpacing: -0.35,
    color: QuiraColors.ink,
  );

  static const TextStyle titleLarge = TextStyle(
    fontFamily: bodyFamily,
    fontFamilyFallback: bodyFallback,
    fontSize: 17.5,
    height: 1.3,
    fontWeight: FontWeight.w600,
    fontVariations: _semibold,
    letterSpacing: -0.2,
    color: QuiraColors.ink,
  );

  static const TextStyle titleMedium = TextStyle(
    fontFamily: bodyFamily,
    fontFamilyFallback: bodyFallback,
    fontSize: 15.5,
    height: 1.35,
    fontWeight: FontWeight.w600,
    fontVariations: _semibold,
    letterSpacing: -0.1,
    color: QuiraColors.ink,
  );

  static const TextStyle bodyLarge = TextStyle(
    fontFamily: bodyFamily,
    fontFamilyFallback: bodyFallback,
    fontSize: 15,
    height: 1.55,
    fontWeight: FontWeight.w400,
    fontVariations: _regular,
    letterSpacing: 0,
    color: QuiraColors.inkSecondary,
  );

  static const TextStyle bodyMedium = TextStyle(
    fontFamily: bodyFamily,
    fontFamilyFallback: bodyFallback,
    fontSize: 14,
    height: 1.5,
    fontWeight: FontWeight.w400,
    fontVariations: _regular,
    letterSpacing: 0,
    color: QuiraColors.inkSecondary,
  );

  static const TextStyle bodySmall = TextStyle(
    fontFamily: bodyFamily,
    fontFamilyFallback: bodyFallback,
    fontSize: 12.5,
    height: 1.45,
    fontWeight: FontWeight.w400,
    fontVariations: _regular,
    letterSpacing: 0.05,
    color: QuiraColors.inkMuted,
  );

  static const TextStyle labelLarge = TextStyle(
    fontFamily: bodyFamily,
    fontFamilyFallback: bodyFallback,
    fontSize: 14,
    height: 1.2,
    fontWeight: FontWeight.w600,
    fontVariations: _semibold,
    letterSpacing: 0,
    color: QuiraColors.ink,
  );

  static const TextStyle labelMedium = TextStyle(
    fontFamily: bodyFamily,
    fontFamilyFallback: bodyFallback,
    fontSize: 12,
    height: 1.2,
    fontWeight: FontWeight.w600,
    fontVariations: _semibold,
    letterSpacing: 0.1,
    color: QuiraColors.inkSecondary,
  );

  static const TextStyle labelSmall = TextStyle(
    fontFamily: bodyFamily,
    fontFamilyFallback: bodyFallback,
    fontSize: 11,
    height: 1.2,
    fontWeight: FontWeight.w600,
    fontVariations: _semibold,
    letterSpacing: 0.2,
    color: QuiraColors.inkMuted,
  );

  static const TextStyle eyebrow = TextStyle(
    fontFamily: bodyFamily,
    fontFamilyFallback: bodyFallback,
    fontSize: 11,
    height: 1.3,
    fontWeight: FontWeight.w700,
    fontVariations: _bold,
    letterSpacing: 1.15,
    color: QuiraColors.inkMuted,
  );

  static const TextStyle button = TextStyle(
    fontFamily: bodyFamily,
    fontFamilyFallback: bodyFallback,
    fontSize: 14.5,
    height: 1.15,
    fontWeight: FontWeight.w600,
    fontVariations: _semibold,
    letterSpacing: 0.05,
  );

  static const TextStyle navLabel = TextStyle(
    fontFamily: bodyFamily,
    fontFamilyFallback: bodyFallback,
    fontSize: 10.5,
    height: 1.15,
    fontWeight: FontWeight.w600,
    fontVariations: _semibold,
    letterSpacing: 0.1,
  );

  static const TextStyle dial = TextStyle(
    fontFamily: displayFamily,
    fontFamilyFallback: displayFallback,
    fontSize: 44,
    height: 1.0,
    fontWeight: FontWeight.w400,
    fontVariations: _display,
    letterSpacing: -0.44,
  );

  static const TextStyle glyph = TextStyle(
    fontFamily: displayFamily,
    fontFamilyFallback: displayFallback,
    fontSize: 18,
    height: 1.0,
    fontWeight: FontWeight.w400,
    fontVariations: _display,
    letterSpacing: -0.18,
  );

  static const TextStyle regular = TextStyle(
    fontFamily: bodyFamily,
    fontFamilyFallback: bodyFallback,
    fontSize: 14,
    height: 1.5,
    fontWeight: FontWeight.w400,
    fontVariations: _regular,
    color: QuiraColors.inkSecondary,
  );

  static const TextStyle semibold = TextStyle(
    fontFamily: bodyFamily,
    fontFamilyFallback: bodyFallback,
    fontSize: 14,
    height: 1.4,
    fontWeight: FontWeight.w600,
    fontVariations: _semibold,
    color: QuiraColors.ink,
  );
}
