import 'package:flutter/material.dart';

import '../../core/design/quira_tokens.dart';
import '../../features/onboarding/domain/subject_catalogue.dart';
import 'quira_layout.dart';
import 'subject_emblem.dart';

class SubjectTile extends StatelessWidget {
  const SubjectTile({
    required this.subject,
    required this.selected,
    required this.required,
    required this.onTap,
    super.key,
    this.compact = false,
  });

  final Subject subject;
  final bool selected;
  final bool required;
  final VoidCallback onTap;
  final bool compact;

  @override
  Widget build(BuildContext context) {
    final semanticsLabel =
        required ? '${subject.title}, required subject' : subject.title;

    return Semantics(
      container: true,
      button: true,
      selected: selected,
      label: semanticsLabel,
      hint: required
          ? 'Included for this examination and cannot be removed'
          : selected
              ? 'Selected. Tap to remove'
              : 'Tap to select',
      onTap: onTap,
      child: ExcludeSemantics(
        child: QuiraFocusRing(
          radius: QuiraRadius.md,
          child: Material(
            color: QuiraColors.transparent,
            child: InkWell(
              onTap: onTap,
              borderRadius: QuiraRadius.card,
              focusColor: QuiraColors.accent.withValues(alpha: 0.14),
              child: AnimatedContainer(
                duration: QuiraMotion.scaled(context, QuiraMotion.fast),
                curve: QuiraMotion.move,
                constraints: BoxConstraints(minHeight: compact ? 60 : 68),
                padding: EdgeInsets.symmetric(
                  horizontal: compact ? 14 : QuiraSpacing.md,
                  vertical: compact ? 10 : 12,
                ),
                decoration: BoxDecoration(
                  color:
                      selected ? QuiraColors.accentSoft : QuiraColors.surface,
                  borderRadius: QuiraRadius.hero,
                  border: Border.all(
                    color: selected
                        ? Colors.transparent
                        : QuiraColors.line.withValues(alpha: 0.7),
                  ),
                  boxShadow:
                      selected ? QuiraElevation.soft : QuiraElevation.flat,
                ),
                child: Row(
                  children: [
                    SubjectEmblem(
                      code: subject.code,
                      size: compact ? 40 : 46,
                    ),
                    const SizedBox(width: 14),
                    Expanded(
                      child: Column(
                        mainAxisSize: MainAxisSize.min,
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          Text(
                            subject.title,
                            maxLines: 2,
                            overflow: TextOverflow.ellipsis,
                            style: QuiraType.bodyLarge.copyWith(
                              color: QuiraColors.ink,
                              fontWeight: FontWeight.w600,
                              height: 1.25,
                            ),
                          ),
                          if (required) ...[
                            const SizedBox(height: 3),
                            Row(
                              mainAxisSize: MainAxisSize.min,
                              children: [
                                Icon(
                                  Icons.lock_outline_rounded,
                                  size: 12,
                                  color: QuiraColors.inkMuted,
                                ),
                                const SizedBox(width: 4),
                                Text(
                                  'Required',
                                  style: QuiraType.bodySmall.copyWith(
                                    color: QuiraColors.inkMuted,
                                  ),
                                ),
                              ],
                            ),
                          ],
                        ],
                      ),
                    ),
                    const SizedBox(width: QuiraSpacing.xs),
                    _SelectionMark(selected: selected, required: required),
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

class _SelectionMark extends StatelessWidget {
  const _SelectionMark({required this.selected, required this.required});

  final bool selected;
  final bool required;

  @override
  Widget build(BuildContext context) {
    if (!selected) {
      return Container(
        width: 26,
        height: 26,
        decoration: BoxDecoration(
          shape: BoxShape.circle,
          border: Border.all(color: QuiraColors.lineStrong),
        ),
        child: const Icon(
          Icons.add_rounded,
          size: 16,
          color: QuiraColors.inkMuted,
        ),
      );
    }

    return Container(
      width: 26,
      height: 26,
      decoration: BoxDecoration(
        shape: BoxShape.circle,
        color: required ? QuiraColors.brown : QuiraColors.accent,
      ),
      child: Icon(
        required ? Icons.lock_rounded : Icons.check_rounded,
        size: 15,
        color: required ? QuiraColors.onBrown : QuiraColors.onAccent,
      ),
    );
  }
}
