import 'package:flutter/material.dart';

import '../../core/design/quira_tokens.dart';
import 'quira_layout.dart';

enum QuiraButtonVariant { primary, secondary, ghost, night }

enum QuiraButtonSize { regular, compact }

class QuiraButton extends StatelessWidget {
  const QuiraButton({
    required this.label,
    required this.onPressed,
    super.key,
    this.variant = QuiraButtonVariant.primary,
    this.size = QuiraButtonSize.regular,
    this.icon,
    this.loading = false,
    this.expand = false,
    this.semanticLabel,
  });

  final String label;
  final VoidCallback? onPressed;
  final QuiraButtonVariant variant;
  final QuiraButtonSize size;
  final IconData? icon;
  final bool loading;
  final bool expand;
  final String? semanticLabel;

  @override
  Widget build(BuildContext context) {
    final enabled = onPressed != null && !loading;

    final (background, foreground, border) = switch (variant) {
      QuiraButtonVariant.primary => (
          enabled ? QuiraColors.accent : QuiraColors.accentSoft,
          enabled ? QuiraColors.onAccent : QuiraColors.inkMuted,
          null,
        ),
      QuiraButtonVariant.secondary => (
          QuiraColors.surface,
          enabled ? QuiraColors.ink : QuiraColors.inkFaint,
          enabled ? QuiraColors.lineStrong : QuiraColors.line,
        ),
      QuiraButtonVariant.ghost => (
          QuiraColors.transparent,
          enabled ? QuiraColors.brown : QuiraColors.inkFaint,
          null,
        ),
      QuiraButtonVariant.night => (
          enabled ? QuiraColors.onNight : QuiraColors.nightRaised,
          enabled ? QuiraColors.brownDeep : QuiraColors.onNightMuted,
          null,
        ),
    };

    final height = size == QuiraButtonSize.compact ? 48.0 : 52.0;
    final horizontal = size == QuiraButtonSize.compact ? 16.0 : 20.0;

    return Semantics(
      button: true,
      enabled: enabled,
      label: semanticLabel ?? (loading ? '$label, loading' : label),
      child: ExcludeSemantics(
        child: QuiraFocusRing(
          radius: QuiraRadius.sm,
          child: Material(
            color: background,
            shape: RoundedRectangleBorder(
              borderRadius: QuiraRadius.button,
              side:
                  border == null ? BorderSide.none : BorderSide(color: border),
            ),
            clipBehavior: Clip.antiAlias,
            child: InkWell(
              onTap: enabled ? onPressed : null,
              focusColor: foreground.withValues(alpha: 0.18),
              child: Container(
                height: height,
                width: expand ? double.infinity : null,
                constraints: const BoxConstraints(minWidth: 48),
                padding: EdgeInsets.symmetric(horizontal: horizontal),
                child: Row(
                  mainAxisSize: expand ? MainAxisSize.max : MainAxisSize.min,
                  mainAxisAlignment: MainAxisAlignment.center,
                  children: [
                    if (loading) ...[
                      SizedBox(
                        width: 18,
                        height: 18,
                        child: CircularProgressIndicator(
                          strokeWidth: 2,
                          valueColor: AlwaysStoppedAnimation<Color>(foreground),
                        ),
                      ),
                      const SizedBox(width: QuiraSpacing.xs),
                    ] else if (icon != null) ...[
                      Icon(icon, size: 18, color: foreground),
                      const SizedBox(width: QuiraSpacing.xs),
                    ],
                    Flexible(
                      child: Text(
                        label,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: QuiraType.button.copyWith(color: foreground),
                      ),
                    ),
                  ],
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}
