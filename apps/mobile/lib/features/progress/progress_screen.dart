import 'package:flutter/material.dart';

import '../../core/design/quira_tokens.dart';
import '../../features/onboarding/domain/onboarding_profile.dart';
import '../../shared/widgets/quira_badge.dart';
import '../../shared/widgets/quira_brand.dart';
import '../../shared/widgets/quira_glass.dart';
import '../../shared/widgets/quira_layout.dart';
import '../../shared/widgets/quira_progress.dart';

class ProgressScreen extends StatelessWidget {
  const ProgressScreen({required this.profile, super.key});

  final OnboardingProfile profile;

  @override
  Widget build(BuildContext context) {
    return QuiraPage(
      children: [
        Row(
          children: [
            if (MediaQuery.sizeOf(context).width < 720)
              const QuiraWordmark(size: 22),
            const Spacer(),
            const QuiraBadge(
              label: 'Mastery',
              tone: QuiraBadgeTone.neutral,
              icon: Icons.verified_outlined,
            ),
          ],
        ),
        const SizedBox(height: QuiraSpacing.xl),
        Text('Progress', style: QuiraType.displayLarge),
        const SizedBox(height: 6),
        Text(
          'What Quira can see you do, not how long you spent.',
          style: QuiraType.bodyLarge,
        ),
        const SizedBox(height: QuiraSpacing.lg),
        QuiraGlass(
          tone: QuiraGlassTone.dark,
          radius: QuiraRadius.xl,
          padding: const EdgeInsets.all(QuiraSpacing.lg),
          child: LayoutBuilder(
            builder: (context, constraints) {
              final dial = QuiraSegmentedRing(
                value: 0,
                size: constraints.maxWidth < 360 ? 132 : 156,
                stroke: 11,
                segments: 24,
                color: QuiraColors.accent,
                trackColor: QuiraColors.accent,
                railColor: QuiraColors.onNight.withValues(alpha: 0.18),
                child: Column(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    Text(
                      '0%',
                      style: QuiraType.dial.copyWith(
                        color: QuiraColors.onNight,
                      ),
                    ),
                    const SizedBox(height: 2),
                    Text(
                      'mastery',
                      style: QuiraType.bodySmall.copyWith(
                        color: QuiraColors.onNight,
                      ),
                    ),
                  ],
                ),
              );

              final copy = Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  const QuiraBadge(
                    label: 'No mastery recorded',
                    tone: QuiraBadgeTone.night,
                    icon: Icons.hourglass_empty_rounded,
                  ),
                  const SizedBox(height: QuiraSpacing.md),
                  Text(
                    'Your first lesson starts the record.',
                    style: QuiraType.displaySmall.copyWith(
                      fontSize: 22,
                      color: QuiraColors.onNight,
                    ),
                  ),
                  const SizedBox(height: QuiraSpacing.xs),
                  Text(
                    'Quira waits for your own work before it says anything '
                    'about what you know. Nothing here is estimated from time '
                    'spent or screens opened.',
                    style: QuiraType.bodyMedium.copyWith(
                      color: QuiraColors.onNight,
                    ),
                  ),
                  const SizedBox(height: QuiraSpacing.md),
                  Text(
                    '0 of ${profile.subjectCount} subjects practised',
                    style: QuiraType.labelMedium.copyWith(
                      color: QuiraColors.accent,
                    ),
                  ),
                ],
              );

              if (constraints.maxWidth < 460) {
                return Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Center(child: dial),
                    const SizedBox(height: QuiraSpacing.lg),
                    copy,
                  ],
                );
              }

              return Row(
                children: [
                  dial,
                  const SizedBox(width: QuiraSpacing.xl),
                  Expanded(child: copy),
                ],
              );
            },
          ),
        ),
        const SizedBox(height: QuiraSpacing.xxl),
        const QuiraSectionHeader(
          title: 'What progress will show',
          subtitle: 'Three dimensions Quira will build from your work.',
        ),
        const SizedBox(height: QuiraSpacing.md),
        const QuiraSurface(
          padding: EdgeInsets.zero,
          child: Column(
            children: [
              _DimensionRow(
                icon: Icons.lightbulb_outline_rounded,
                title: 'Understanding',
                description: 'Can you explain the idea in your own words?',
              ),
              Divider(
                indent: QuiraSpacing.md,
                endIndent: QuiraSpacing.md,
              ),
              _DimensionRow(
                icon: Icons.extension_outlined,
                title: 'Application',
                description: 'Can you use it in a problem you have not seen?',
              ),
              Divider(
                indent: QuiraSpacing.md,
                endIndent: QuiraSpacing.md,
              ),
              _DimensionRow(
                icon: Icons.update_rounded,
                title: 'Retention',
                description: 'Does it stay with you after time has passed?',
              ),
            ],
          ),
        ),
        const SizedBox(height: QuiraSpacing.lg),
        const QuiraNotice(
          icon: Icons.timelapse_rounded,
          message: 'Quira does not use streaks. Consistency only matters when '
              'it produces proof of learning.',
        ),
      ],
    );
  }
}

class _DimensionRow extends StatelessWidget {
  const _DimensionRow({
    required this.icon,
    required this.title,
    required this.description,
  });

  final IconData icon;
  final String title;
  final String description;

  @override
  Widget build(BuildContext context) {
    return Padding(
      padding: const EdgeInsets.all(QuiraSpacing.md),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Container(
            width: 40,
            height: 40,
            decoration: BoxDecoration(
              color: QuiraColors.accentSoft,
              borderRadius: BorderRadius.circular(QuiraRadius.sm),
            ),
            child: Icon(icon, size: 20, color: QuiraColors.brown),
          ),
          const SizedBox(width: QuiraSpacing.sm),
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Row(
                  children: [
                    Expanded(
                      child: Text(title, style: QuiraType.titleMedium),
                    ),
                    const QuiraBadge(
                      label: 'Not started',
                      tone: QuiraBadgeTone.neutral,
                    ),
                  ],
                ),
                const SizedBox(height: 4),
                Text(description, style: QuiraType.bodySmall),
                const SizedBox(height: QuiraSpacing.sm),
                const QuiraProgressBar(
                  value: 0,
                  height: 5,
                  trackColor: QuiraColors.accentSoft,
                ),
              ],
            ),
          ),
        ],
      ),
    );
  }
}
