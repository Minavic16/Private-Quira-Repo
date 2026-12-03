import 'package:material_ui/material_ui.dart';

import '../design/quira_tokens.dart';

/// The production light theme. Quira is intentionally light-first: the warm
/// paper canvas is part of the identity and the dark surfaces are reserved for
/// immersive focus moments rather than a global dark mode.
abstract final class QuiraTheme {
  static ThemeData get light {
    final colorScheme =
        ColorScheme.fromSeed(
          seedColor: QuiraColors.brown,
          brightness: Brightness.light,
        ).copyWith(
          primary: QuiraColors.accent,
          onPrimary: QuiraColors.onAccent,
          primaryContainer: QuiraColors.accentSoft,
          onPrimaryContainer: QuiraColors.onAccent,
          secondary: QuiraColors.brown,
          onSecondary: QuiraColors.onBrown,
          secondaryContainer: QuiraColors.brownSoft,
          onSecondaryContainer: QuiraColors.brownDeep,
          tertiary: QuiraColors.accent,
          onTertiary: QuiraColors.onAccent,
          surface: QuiraColors.surface,
          onSurface: QuiraColors.ink,
          onSurfaceVariant: QuiraColors.inkSecondary,
          outline: QuiraColors.lineStrong,
          outlineVariant: QuiraColors.line,
          error: QuiraColors.danger,
          onError: QuiraColors.onBrown,
          errorContainer: QuiraColors.dangerSoft,
          onErrorContainer: QuiraColors.brownDeep,
        );

    return ThemeData(
      useMaterial3: true,
      brightness: Brightness.light,
      colorScheme: colorScheme,
      scaffoldBackgroundColor: QuiraColors.transparent,
      canvasColor: QuiraColors.canvas,
      cardColor: QuiraColors.surface,
      dividerColor: QuiraColors.line,
      disabledColor: QuiraColors.inkFaint,
      textTheme: _textTheme,
      primaryTextTheme: _textTheme,
      splashFactory: InkRipple.splashFactory,
      visualDensity: VisualDensity.standard,
      materialTapTargetSize: MaterialTapTargetSize.padded,
      appBarTheme: const AppBarTheme(
        backgroundColor: QuiraColors.transparent,
        surfaceTintColor: QuiraColors.transparent,
        foregroundColor: QuiraColors.ink,
        elevation: 0,
        scrolledUnderElevation: 0,
        centerTitle: false,
      ),
      inputDecorationTheme: InputDecorationTheme(
        filled: true,
        fillColor: const Color(0xFFFFFDF9),
        isDense: false,
        contentPadding: const EdgeInsets.symmetric(
          horizontal: 18,
          vertical: 19,
        ),
        hintStyle: QuiraType.bodyMedium.copyWith(color: QuiraColors.inkFaint),
        errorStyle: QuiraType.bodySmall.copyWith(color: QuiraColors.danger),
        border: _fieldBorder(QuiraColors.line),
        enabledBorder: _fieldBorder(QuiraColors.line),
        focusedBorder: _fieldBorder(QuiraColors.brown, width: 2),
        errorBorder: _fieldBorder(QuiraColors.danger),
        focusedErrorBorder: _fieldBorder(QuiraColors.danger, width: 1.6),
        disabledBorder: _fieldBorder(QuiraColors.line),
        prefixIconColor: QuiraColors.inkMuted,
        suffixIconColor: QuiraColors.inkMuted,
      ),
      filledButtonTheme: FilledButtonThemeData(
        style: FilledButton.styleFrom(
          minimumSize: const Size(48, 52),
          backgroundColor: QuiraColors.accent,
          foregroundColor: QuiraColors.onAccent,
          disabledBackgroundColor: QuiraColors.accentSoft,
          disabledForegroundColor: QuiraColors.inkMuted,
          textStyle: QuiraType.button,
          shape: const RoundedRectangleBorder(borderRadius: QuiraRadius.button),
        ),
      ),
      textButtonTheme: TextButtonThemeData(
        style: TextButton.styleFrom(
          minimumSize: const Size(48, 48),
          foregroundColor: QuiraColors.brown,
          textStyle: QuiraType.labelLarge,
          shape: const RoundedRectangleBorder(borderRadius: QuiraRadius.button),
        ),
      ),
      iconButtonTheme: IconButtonThemeData(
        style: IconButton.styleFrom(
          minimumSize: const Size(48, 48),
          foregroundColor: QuiraColors.ink,
          highlightColor: QuiraColors.brownSoft,
        ),
      ),
      snackBarTheme: SnackBarThemeData(
        behavior: SnackBarBehavior.floating,
        backgroundColor: QuiraColors.brownDeep,
        contentTextStyle: QuiraType.bodyMedium.copyWith(
          color: QuiraColors.onBrown,
        ),
        actionTextColor: QuiraColors.nightAccent,
        elevation: 8,
        insetPadding: const EdgeInsets.fromLTRB(20, 0, 20, 20),
        shape: const RoundedRectangleBorder(
          borderRadius: BorderRadius.all(Radius.circular(QuiraRadius.sm)),
        ),
      ),
      bottomSheetTheme: const BottomSheetThemeData(
        backgroundColor: QuiraColors.surface,
        surfaceTintColor: QuiraColors.transparent,
        modalBackgroundColor: QuiraColors.surface,
        modalBarrierColor: Color(0x66241F1A),
        shape: RoundedRectangleBorder(
          borderRadius: BorderRadius.vertical(
            top: Radius.circular(QuiraRadius.xl),
          ),
        ),
        showDragHandle: true,
      ),
      dialogTheme: const DialogThemeData(
        backgroundColor: QuiraColors.surface,
        surfaceTintColor: QuiraColors.transparent,
        shape: RoundedRectangleBorder(
          borderRadius: BorderRadius.all(Radius.circular(QuiraRadius.lg)),
        ),
      ),
      dividerTheme: const DividerThemeData(
        color: QuiraColors.line,
        thickness: 1,
        space: 1,
      ),
      textSelectionTheme: const TextSelectionThemeData(
        cursorColor: QuiraColors.accent,
        selectionColor: QuiraColors.accentSoft,
        selectionHandleColor: QuiraColors.brown,
      ),
      progressIndicatorTheme: const ProgressIndicatorThemeData(
        color: QuiraColors.accent,
        linearTrackColor: QuiraColors.accentSoft,
        circularTrackColor: QuiraColors.accentSoft,
      ),
      tooltipTheme: TooltipThemeData(
        decoration: BoxDecoration(
          color: QuiraColors.brownDeep,
          borderRadius: BorderRadius.circular(QuiraRadius.xs),
        ),
        textStyle: QuiraType.bodySmall.copyWith(color: QuiraColors.onBrown),
      ),
    );
  }

  static OutlineInputBorder _fieldBorder(Color color, {double width = 1}) {
    return OutlineInputBorder(
      borderRadius: QuiraRadius.field,
      borderSide: BorderSide(color: color, width: width),
    );
  }

  static const TextTheme _textTheme = TextTheme(
    displayLarge: QuiraType.displayLarge,
    displayMedium: QuiraType.displayMedium,
    displaySmall: QuiraType.displaySmall,
    headlineLarge: QuiraType.displaySmall,
    headlineMedium: QuiraType.headlineMedium,
    headlineSmall: QuiraType.headlineMedium,
    titleLarge: QuiraType.titleLarge,
    titleMedium: QuiraType.titleMedium,
    titleSmall: QuiraType.labelLarge,
    bodyLarge: QuiraType.bodyLarge,
    bodyMedium: QuiraType.bodyMedium,
    bodySmall: QuiraType.bodySmall,
    labelLarge: QuiraType.labelLarge,
    labelMedium: QuiraType.labelMedium,
    labelSmall: QuiraType.labelSmall,
  );
}
