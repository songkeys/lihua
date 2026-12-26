import { type JSX, Text, View } from "nsh";

/** What stands in front of words, in the middle of their first line however large they are. The class is that of the words. */
export const Lead = (props: { class: string; children: JSX.Element }) => (
  <View class="shrink-0 flex-row items-center self-start">
    <Text class={`w-0 ${props.class}`} accessibilityElementsHidden>
      {"\u200b"}
    </Text>
    {props.children}
  </View>
);
