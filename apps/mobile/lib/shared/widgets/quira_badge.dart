import 'package:flutter/material.dart';

import '../../core/design/quira_tokens.dart';

enum QuiraBadgeTone { neutral, brand, success, accent, error, night }

class QuiraBadge extends StatelessWidget {
  const QuiraBadge({
    required this.label,
    super.key,
    this.tone = QuiraBadgeTone.neutral,
    this.icon,
  });

  final String label;
  final QuiraBadgeTone tone;
  final IconData? icon;

  @override
  Widget build(BuildContext context) {
    final (background, foreground) = switch (tone) {
      QuiraBadgeTone.neutral => (
          QuiraColors.surfaceSunken,
          QuiraColors.inkSecondary,
        ),
      QuiraBadgeTone.brand => (QuiraColors.brownSoft, QuiraColors.brown),
      QuiraBadgeTone.success => (QuiraColors.successSoft, QuiraColors.success),
      QuiraBadgeTone.accent => (QuiraColors.accentSoft, QuiraColors.brownDeep),
      QuiraBadgeTone.error => (QuiraColors.dangerSoft, QuiraColors.danger),
      QuiraBadgeTone.night => (
          QuiraColors.onNight.withValues(alpha: 0.1),
          QuiraColors.onNight,
        ),
    };

    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 4),
      decoration: BoxDecoration(
        color: background,
        borderRadius: const BorderRadius.all(Radius.circular(QuiraRadius.pill)),
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          if (icon != null) ...[
            Icon(icon, size: 12, color: foreground),
            const SizedBox(width: 4),
          ],
          Flexible(
            child: Text(
              label,
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
              style: QuiraType.labelSmall.copyWith(
                color: foreground,
                fontSize: 10.5,
                letterSpacing: 0.1,
              ),
            ),
          ),
        ],
      ),
    );
  }
}
