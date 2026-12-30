use super::*;

#[test]
fn every_element_gets_a_line_and_stays_as_written() {
    let text = r#"<?xml version="1.0"?><!-- top --><s:a xmlns:s='urn:x' b = "1 > 0"><c>x &amp; y</c>
        <d/><e></e><!-- in --><f><g><![CDATA[<h>]]></g></f></s:a >"#;
    assert_eq!(
        reindent(text).unwrap(),
        r#"<?xml version="1.0"?>
<!-- top -->
<s:a xmlns:s='urn:x' b = "1 > 0">
  <c>x &amp; y</c>
  <d/>
  <e></e>
  <!-- in -->
  <f>
    <g><![CDATA[<h>]]></g>
  </f>
</s:a >"#
    );
}

#[test]
fn text_between_elements_is_not_touched() {
    for text in [
        "<p>one <b>two</b> <i>three</i></p>",
        "<p>  </p>",
        "<p xml:space=\"preserve\"> <b/> </p>",
    ] {
        assert_eq!(reindent(text).as_deref(), Some(text));
    }
}

#[test]
fn indented_text_does_not_change_again() {
    let once = reindent("<a><b><c/></b></a>").unwrap();
    assert_eq!(reindent(&once), Some(once));
}

#[test]
fn other_text_is_left_to_the_caller() {
    for text in ["", "text", "<a>", "<!DOCTYPE a><a/>"] {
        assert_eq!(reindent(text), None, "{text}");
    }
    let nested = |depth: usize| format!("{}<b/>{}", "<a>".repeat(depth), "</a>".repeat(depth));
    assert!(reindent(&nested(100)).is_some());
    assert_eq!(reindent(&nested(50_000)), None);
}
