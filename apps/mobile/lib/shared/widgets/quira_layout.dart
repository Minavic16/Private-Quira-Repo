import 'package:flutter/material.dart';

import '../../core/design/quira_tokens.dart';

class QuiraPage extends StatelessWidget {
  const QuiraPage({
    required this.children,
    super.key,
    this.topPadding = QuiraSpacing.sm,
    this.bottomPadding = QuiraSpacing.xxxl,
  });

  final List<Widget> children;
  final double topPadding;
  final double bottomPadding;

  @override
  Widget build(BuildContext context) {
    final phone = MediaQuery.sizeOf(context).width < 720;

    return SafeArea(
      bottom: false,
      child: LayoutBuilder(
        builder: (context, constraints) {
          final horizontal =
              constraints.maxWidth >= 720 ? QuiraSpacing.xxxl : QuiraSpacing.lg;
          final maxWidth = constraints.maxWidth >= 1080 ? 880.0 : 760.0;

          return SingleChildScrollView(
            padding: EdgeInsets.fromLTRB(
              horizontal,
              topPadding,
              horizontal,
              // The floating tab bar is inset 12px and roughly 68px tall, so
              // phone content needs room to scroll clear of it.
              phone ? 116 : bottomPadding,
            ),
            child: Center(
              child: ConstrainedBox(
                constraints: BoxConstraints(maxWidth: maxWidth),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: children,
                ),
              ),
            ),
          );
        },
      ),
    );
  }
}

class QuiraSectionHeader extends StatelessWidget {
  const QuiraSectionHeader({
    required this.title,
    super.key,
    this.eyebrow,
    this.subtitle,
    this.trailing,
  });

  final String title;
  final String? eyebrow;
  final String? subtitle;
  final Widget? trailing;

  @override
  Widget build(BuildContext context) {
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        if (eyebrow != null) ...[
          Text(eyebrow!.toUpperCase(), style: QuiraType.eyebrow),
          const SizedBox(height: QuiraSpacing.xs),
        ],
        Row(
          crossAxisAlignment: CrossAxisAlignment.center,
          children: [
            Expanded(
              child: Text(title, style: QuiraType.headlineMedium),
            ),
            if (trailing != null) ...[
              const SizedBox(width: QuiraSpacing.sm),
              trailing!,
            ],
          ],
        ),
        if (subtitle != null) ...[
          const SizedBox(height: 6),
          Text(subtitle!, style: QuiraType.bodyMedium),
        ],
      ],
    );
  }
}

class QuiraSurface extends StatelessWidget {
  const QuiraSurface({
    required this.child,
    super.key,
    this.padding = const EdgeInsets.all(QuiraSpacing.md),
    this.color = QuiraColors.surface,
    this.borderColor = QuiraColors.line,
    this.radius = QuiraRadius.cardLarge,
    this.showShadow = false,
  });

  final Widget child;
  final EdgeInsetsGeometry padding;
  final Color color;
  final Color borderColor;
  final BorderRadius radius;
  final bool showShadow;

  @override
  Widget build(BuildContext context) {
    return Container(
      padding: padding,
      decoration: BoxDecoration(
        color: color,
        borderRadius: radius,
        border: Border.all(color: borderColor),
        boxShadow: showShadow ? QuiraElevation.card : QuiraElevation.flat,
      ),
      child: child,
    );
  }
}

class QuiraNotice extends StatelessWidget {
  const QuiraNotice({
    required this.message,
    super.key,
    this.icon = Icons.info_outline_rounded,
    this.tone = QuiraNoticeTone.neutral,
  });

  final String message;
  final IconData icon;
  final QuiraNoticeTone tone;

  @override
  Widget build(BuildContext context) {
    final (background, foreground) = switch (tone) {
      QuiraNoticeTone.neutral => (
          QuiraColors.surfaceSunken,
          QuiraColors.inkSecondary,
        ),
      QuiraNoticeTone.error => (QuiraColors.dangerSoft, QuiraColors.danger),
      QuiraNoticeTone.success => (QuiraColors.successSoft, QuiraColors.success),
    };

    return Container(
      padding: const EdgeInsets.symmetric(
        horizontal: QuiraSpacing.sm,
        vertical: 10,
      ),
      decoration: BoxDecoration(
        color: background,
        borderRadius: const BorderRadius.all(Radius.circular(QuiraRadius.sm)),
      ),
      child: Row(
        children: [
          Icon(icon, size: 16, color: foreground),
          const SizedBox(width: QuiraSpacing.xs),
          Expanded(
            child: Text(
              message,
              style: QuiraType.bodySmall.copyWith(color: foreground),
            ),
          ),
        ],
      ),
    );
  }
}

enum QuiraNoticeTone { neutral, error, success }

class QuiraEmptyState extends StatelessWidget {
  const QuiraEmptyState({
    required this.icon,
    required this.title,
    required this.message,
    super.key,
    this.action,
    this.accent = QuiraColors.brown,
    this.background = QuiraColors.brownSoft,
  });

  final IconData icon;
  final String title;
  final String message;
  final Widget? action;
  final Color accent;
  final Color background;

  @override
  Widget build(BuildContext context) {
    return QuiraSurface(
      padding: const EdgeInsets.all(QuiraSpacing.lg),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Container(
            width: 44,
            height: 44,
            decoration: BoxDecoration(
              color: background,
              borderRadius: BorderRadius.circular(QuiraRadius.sm),
            ),
            child: Icon(icon, size: 22, color: accent),
          ),
          const SizedBox(height: QuiraSpacing.md),
          Text(title, style: QuiraType.titleMedium),
          const SizedBox(height: 6),
          Text(message, style: QuiraType.bodyMedium),
          if (action != null) ...[
            const SizedBox(height: QuiraSpacing.md),
            action!,
          ],
        ],
      ),
    );
  }
}

/// Draws a high-contrast marigold ring around [child] whenever it or one of
/// its descendants holds keyboard focus. The inner InkWell keeps ownership of
/// focus and activation, so this only adds the missing visual state.
class QuiraFocusRing extends StatefulWidget {
  const QuiraFocusRing({
    required this.child,
    super.key,
    this.radius = QuiraRadius.md,
  });

  final Widget child;
  final double radius;

  @override
  State<QuiraFocusRing> createState() => _QuiraFocusRingState();
}

class _QuiraFocusRingState extends State<QuiraFocusRing> {
  bool _focused = false;

  @override
  void initState() {
    super.initState();
    FocusManager.instance.addHighlightModeListener(_handleHighlightMode);
  }

  @override
  void dispose() {
    FocusManager.instance.removeHighlightModeListener(_handleHighlightMode);
    super.dispose();
  }

  void _handleHighlightMode(FocusHighlightMode mode) {
    if (mounted) setState(() {});
  }

  @override
  Widget build(BuildContext context) {
    final showRing = _focused &&
        FocusManager.instance.highlightMode == FocusHighlightMode.traditional;

    return Focus(
      canRequestFocus: false,
      onFocusChange: (focused) {
        if (focused == _focused || !mounted) return;
        setState(() => _focused = focused);
      },
      child: Stack(
        children: [
          widget.child,
          if (showRing)
            Positioned.fill(
              child: IgnorePointer(
                child: DecoratedBox(
                  key: const ValueKey('quira-focus-ring'),
                  decoration: BoxDecoration(
                    borderRadius: BorderRadius.circular(widget.radius + 2),
                    border: Border.all(
                      color: QuiraColors.accent,
                      width: 2,
                    ),
                  ),
                ),
              ),
            ),
        ],
      ),
    );
  }
}
