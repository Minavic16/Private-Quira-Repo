import 'package:flutter/material.dart';

import '../../core/design/quira_tokens.dart';
import '../../core/design/subject_visuals.dart';
import '../../features/onboarding/domain/onboarding_profile.dart';
import '../../features/onboarding/domain/subject_catalogue.dart';
import '../../shared/widgets/quira_brand.dart';
import '../../shared/widgets/quira_button.dart';
import '../../shared/widgets/quira_layout.dart';
import '../../shared/widgets/subject_emblem.dart';

class ProfileScreen extends StatelessWidget {
  const ProfileScreen({
    required this.profile,
    required this.onEditSetup,
    super.key,
  });

  final OnboardingProfile profile;
  final Future<void> Function() onEditSetup;

  @override
  Widget build(BuildContext context) {
    return QuiraPage(
      children: [
        Row(
          children: [
            if (MediaQuery.sizeOf(context).width < 720)
              const QuiraWordmark(size: 22),
          ],
        ),
        const SizedBox(height: QuiraSpacing.xl),
        Text('Profile', style: QuiraType.displayLarge),
        const SizedBox(height: 6),
        Text(
          'Your setup and subject choices.',
          style: QuiraType.bodyLarge,
        ),
        const SizedBox(height: QuiraSpacing.lg),
        QuiraSurface(
          showShadow: true,
          padding: const EdgeInsets.all(QuiraSpacing.lg),
          child: Row(
            children: [
              QuiraAvatar(initial: profile.initial, size: 58),
              const SizedBox(width: QuiraSpacing.md),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      profile.displayName,
                      maxLines: 2,
                      overflow: TextOverflow.ellipsis,
                      style: QuiraType.displaySmall.copyWith(fontSize: 24),
                    ),
                    const SizedBox(height: 3),
                    Text(profile.exam.label, style: QuiraType.bodySmall),
                  ],
                ),
              ),
            ],
          ),
        ),
        const SizedBox(height: QuiraSpacing.xxl),
        const QuiraSectionHeader(title: 'Your setup'),
        const SizedBox(height: QuiraSpacing.md),
        QuiraSurface(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              _SetupRow(
                icon: Icons.school_outlined,
                label: 'Examination',
                value: profile.exam.label,
              ),
              const Divider(height: QuiraSpacing.xl),
              _SetupRow(
                icon: Icons.menu_book_outlined,
                label: 'Subjects',
                value: '${profile.subjectCount} selected',
              ),
              const SizedBox(height: QuiraSpacing.md),
              Wrap(
                spacing: QuiraSpacing.xs,
                runSpacing: QuiraSpacing.xs,
                children: [
                  for (final subject in profile.subjects)
                    _SubjectChip(subject: subject),
                ],
              ),
              const SizedBox(height: QuiraSpacing.lg),
              QuiraButton(
                label: 'Edit setup',
                icon: Icons.tune_rounded,
                variant: QuiraButtonVariant.secondary,
                expand: true,
                onPressed: () => onEditSetup(),
              ),
            ],
          ),
        ),
        const SizedBox(height: QuiraSpacing.xxl),
        const QuiraSectionHeader(title: 'This device'),
        const SizedBox(height: QuiraSpacing.md),
        const QuiraSurface(
          padding: EdgeInsets.all(QuiraSpacing.md),
          child: _DetailRow(
            icon: Icons.lock_outline_rounded,
            title: 'Stays on this device',
            subtitle: 'Your name, exam and subjects are stored locally in this '
                'build and are not sent to a server.',
          ),
        ),
      ],
    );
  }
}

class _SubjectChip extends StatelessWidget {
  const _SubjectChip({required this.subject});

  final Subject subject;

  @override
  Widget build(BuildContext context) {
    final visual = subjectVisual(subject.code);

    return Container(
      padding: const EdgeInsets.fromLTRB(4, 4, 10, 4),
      decoration: BoxDecoration(
        color: visual.soft,
        borderRadius: BorderRadius.circular(QuiraRadius.pill),
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          SubjectEmblem(code: subject.code, size: 22),
          const SizedBox(width: 6),
          Flexible(
            child: Text(
              subject.title,
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
              style: QuiraType.bodySmall.copyWith(color: visual.deep),
            ),
          ),
        ],
      ),
    );
  }
}

class _SetupRow extends StatelessWidget {
  const _SetupRow({
    required this.icon,
    required this.label,
    required this.value,
  });

  final IconData icon;
  final String label;
  final String value;

  @override
  Widget build(BuildContext context) {
    return Row(
      children: [
        Container(
          width: 34,
          height: 34,
          decoration: BoxDecoration(
            color: QuiraColors.accentSoft,
            borderRadius: BorderRadius.circular(10),
          ),
          child: Icon(icon, size: 18, color: QuiraColors.brown),
        ),
        const SizedBox(width: QuiraSpacing.sm),
        Expanded(child: Text(label, style: QuiraType.titleMedium)),
        Text(value, style: QuiraType.bodySmall),
      ],
    );
  }
}

class _DetailRow extends StatelessWidget {
  const _DetailRow({
    required this.icon,
    required this.title,
    required this.subtitle,
  });

  final IconData icon;
  final String title;
  final String subtitle;

  @override
  Widget build(BuildContext context) {
    return Row(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Icon(icon, size: 20, color: QuiraColors.inkMuted),
        const SizedBox(width: QuiraSpacing.sm),
        Expanded(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text(title, style: QuiraType.titleMedium),
              const SizedBox(height: 3),
              Text(subtitle, style: QuiraType.bodySmall),
            ],
          ),
        ),
      ],
    );
  }
}
