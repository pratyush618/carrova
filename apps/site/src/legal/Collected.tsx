/** What reaches us and what doesn't: one text for the privacy and compliance pages. */
export function Collected() {
  return (
    <>
      <h3>Personal data we collect</h3>
      <p>We receive personal data only when you send it to us, in these two ways:</p>
      <ul>
        <li>
          <strong>Email:</strong> your email address, the name on your account, the content and
          attachments of your message, and the technical headers your email service adds, which can
          include an IP address.
        </li>
        <li>
          <strong>Our GitHub project:</strong> your GitHub username, your public profile and what
          you post, including any error report you submit.
        </li>
      </ul>

      <h3>Data we do not collect</h3>
      <p>
        The Carrova apps and this website do not send us any of the following. We would have it only
        if you put it in a message to us.
      </p>
      <ul>
        <li>Files, settings, keys, tokens or passwords that you move.</li>
        <li>Pairing codes and passphrases.</li>
        <li>
          Texts, call history, contacts, notifications, clipboard contents and shared screens.
        </li>
        <li>Device names, lists of installed apps and the history of your moves.</li>
        <li>Location, IP addresses, and device or advertising identifiers.</li>
        <li>Records of how you use the apps or this website.</li>
        <li>Account or payment details. Carrova has no accounts and takes no payments.</li>
      </ul>

      <h3>Data GitHub collects</h3>
      <p>
        GitHub, Inc. hosts this website, the downloads and the updates. It receives your IP address
        and standard request details when you use them. We have no access to those logs. GitHub
        gives us totals, such as the number of downloads of a version, which do not identify you.
      </p>
    </>
  );
}
