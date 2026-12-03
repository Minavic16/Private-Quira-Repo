import 'package:material_ui/material_ui.dart';
import 'package:flutter/services.dart';

import '../../core/design/quira_tokens.dart';
import 'quira_badge.dart';

class QuiraTextField extends StatelessWidget {
  const QuiraTextField({
    required this.label,
    super.key,
    this.controller,
    this.focusNode,
    this.hintText,
    this.helperText,
    this.errorText,
    this.optional = false,
    this.enabled = true,
    this.maxLength,
    this.onChanged,
    this.textInputAction = TextInputAction.next,
    this.textCapitalization = TextCapitalization.sentences,
    this.keyboardType,
    this.autofillHints,
    this.prefixIcon,
  });

  final String label;
  final TextEditingController? controller;
  final FocusNode? focusNode;
  final String? hintText;
  final String? helperText;
  final String? errorText;
  final bool optional;
  final bool enabled;
  final int? maxLength;
  final ValueChanged<String>? onChanged;
  final TextInputAction textInputAction;
  final TextCapitalization textCapitalization;
  final TextInputType? keyboardType;
  final Iterable<String>? autofillHints;
  final Widget? prefixIcon;

  @override
  Widget build(BuildContext context) {
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Row(
          children: [
            Flexible(
              child: Text(
                label,
                style: QuiraType.labelLarge.copyWith(color: QuiraColors.ink),
              ),
            ),
            if (optional) ...[
              const SizedBox(width: QuiraSpacing.xs),
              const QuiraBadge(label: 'Optional', tone: QuiraBadgeTone.neutral),
            ],
          ],
        ),
        const SizedBox(height: QuiraSpacing.xs),
        TextField(
          controller: controller,
          focusNode: focusNode,
          enabled: enabled,
          onChanged: onChanged,
          textInputAction: textInputAction,
          textCapitalization: textCapitalization,
          keyboardType: keyboardType,
          autofillHints: autofillHints,
          maxLength: maxLength,
          inputFormatters: maxLength == null
              ? null
              : [LengthLimitingTextInputFormatter(maxLength)],
          style: QuiraType.bodyLarge.copyWith(color: QuiraColors.ink),
          onTapOutside: (_) => FocusScope.of(context).unfocus(),
          decoration: InputDecoration(
            hintText: hintText,
            helperText: helperText,
            errorText: errorText,
            counterText: '',
            prefixIcon: prefixIcon,
          ),
        ),
      ],
    );
  }
}
