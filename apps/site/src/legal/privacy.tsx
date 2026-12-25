import { Collected } from './Collected';
import { Contact, mountLegal, REPO } from './page';

mountLegal(
  'Privacy policy',
  '23 December 2026',
  <>
    <h2>1. Who we are and what this covers</h2>
    <p>
      Carrova is run by Pratyush Sharma, an individual developer in India (“we”, “us”). We decide
      why and how the personal data in section 2 is used, which makes us its controller under the
      GDPR and its data fiduciary under India’s Digital Personal Data Protection Act, 2023 (DPDP
      Act), where those laws apply. Contact: <Contact />.
    </p>
    <p>
      This policy covers the official Carrova apps for desktop, command line and Android (the
      “apps”) and this website. It does not cover versions changed or distributed by others.
    </p>

    <h2>2. What we collect and what we do not</h2>
    <Collected />

    <h2>3. Why we use it, and our legal basis</h2>
    <ul>
      <li>
        <strong>To answer you and fix problems you report.</strong> GDPR: our legitimate interest in
        supporting and securing Carrova, Article 6(1)(f). DPDP Act: data you gave voluntarily for
        that purpose, section 7(a).
      </li>
      <li>
        <strong>To handle a request about your legal rights.</strong> GDPR: a legal obligation,
        Article 6(1)(c).
      </li>
    </ul>
    <p>
      You do not have to give us any data to use Carrova. We do not sell personal data, use it for
      advertising, or make automated decisions with it.
    </p>

    <h2>4. Who receives it, and where</h2>
    <ul>
      <li>
        <strong>Email service providers</strong> process messages for us. They include Amazon Web
        Services, which receives our mail on servers in Japan. We read it in India.
      </li>
      <li>
        <strong>GitHub</strong>, in the United States, handles data under its own{' '}
        <a href="https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement">
          privacy statement
        </a>
        . Issues and comments in our project are public.
      </li>
      <li>
        <strong>Authorities</strong>, only where the law requires us to disclose data.
      </li>
    </ul>

    <h2>5. How long we keep it</h2>
    <p>
      We delete emails within 12 months of the last message in the conversation, unless the law
      requires us to keep them or we need them for a legal claim. Posts on GitHub stay until you or
      we delete them there.
    </p>

    <h2>6. Data the apps keep on your devices</h2>
    <p>The apps store the data below on your devices. We have no access to it.</p>
    <ul>
      <li>
        <strong>Data you move</strong> is sent encrypted between your devices over your local
        network, or saved in an encrypted file that you create.
      </li>
      <li>
        <strong>Undo copies</strong> of replaced files stay on the receiving computer until you
        remove them, unless you choose a shorter period.
      </li>
      <li>
        <strong>Records of moves</strong> stay until you remove them. In-app notices are kept for 30
        days.
      </li>
      <li>
        <strong>Known devices:</strong> name, operating system, identity key, the number of moves
        and the dates of the first contact and last move. The network hardware (MAC) address is kept
        only if you turn on waking devices.
      </li>
      <li>
        <strong>Shared clipboard:</strong> up to 20 items, in memory. They are written to disk only
        if you turn that on.
      </li>
      <li>
        <strong>Error reports:</strong> see section 9.
      </li>
    </ul>

    <h2>7. Linked Android phones</h2>
    <p>
      If you link a phone, data passes directly between it and your linked devices. When first
      linked, each feature is set as follows, and you can change it:
    </p>
    <ul>
      <li>
        <strong>On:</strong> shared clipboard, notifications and Ring.
      </li>
      <li>
        <strong>Asks each time:</strong> files, Handoff (opening links and files) and screen
        sharing.
      </li>
      <li>
        <strong>Off:</strong> messages and calls.
      </li>
    </ul>
    <p>
      Notifications still need Android’s own permission. If you turn on messages or calls, the phone
      sends texts, call history and contact names to your linked computer. Texts go back 30 days
      unless you change that. On the computer, Carrova holds notifications, texts and call data in
      memory and drops them when the link closes. The computer’s operating system may keep its own
      copy of pop-ups it has shown.
    </p>

    <h2>8. What the apps send over networks</h2>
    <h3>Your local network</h3>
    <p>
      Carrova announces your device so that others can find it. By default, only devices you already
      know can recognise the announcement. Your device name and operating system are visible to
      anyone on the network if you choose “Everyone”, which ends after 10 minutes. Your device name
      is also visible while you offer a pairing code.
    </p>
    <h3>The internet</h3>
    <p>The apps contact GitHub to check for and download:</p>
    <ul>
      <li>
        <strong>app updates:</strong> when you ask, and each time the Android app starts. Desktop
        versions after 0.3.1 also check each time they start;
      </li>
      <li>
        <strong>the list of supported apps</strong>, on computers only: when you ask. Desktop
        versions after 0.3.1 also check when they start and once a day while open.
      </li>
    </ul>
    <p>You can turn the automatic checks off in Settings. They never install anything.</p>
    <p>Carrova adds no user identifier to these requests and no information about your files.</p>

    <h2>9. Error reports</h2>
    <p>
      Error reports are off until you allow them. The app then keeps up to 20 on your device. Each
      holds the app version, operating system, time, error message and names of Carrova’s internal
      functions. The app automatically removes user names, folder paths, phone numbers and
      recognised keys and passwords. Automatic removal can miss something, so read a report before
      you send it.
    </p>
    <p>
      The app never sends a report by itself. If you choose to send one, your browser opens GitHub
      with the text filled in. That passes the text to GitHub. If you then submit it, it becomes
      public under your GitHub username.
    </p>

    <h2>10. This website</h2>
    <p>
      This website sets no cookies and uses no analytics or advertising. If you switch the theme,
      your browser stores that choice under the name “carrova-theme” until you clear it. The home
      page asks api.github.com for the latest version, which gives GitHub your IP address.
    </p>

    <h2>11. Your rights</h2>
    <p>
      These rights concern the data in section 2. Data on your own devices is under your control.
    </p>
    <ul>
      <li>
        <strong>EEA and UK (GDPR, UK GDPR):</strong> where these laws apply, you can ask for access,
        correction, erasure, restriction and a portable copy, where the conditions in Articles 15 to
        20 are met. <strong>You can object to our use of your data under Article 21.</strong> You
        can also complain to your data protection authority.
      </li>
      <li>
        <strong>India (DPDP Act):</strong> the Act gives rights to access (section 11), correction
        and erasure (section 12), grievance redressal (section 13) and nomination of another person
        (section 14). These sections are due to take effect on 13 May 2027. We accept such requests
        now. Once the sections apply, you can complain to the Data Protection Board of India after
        first raising the grievance with us.
      </li>
      <li>
        <strong>California (CCPA):</strong> we do not meet the Act’s definition of a “business”
        (Civil Code section 1798.140(d)). We still accept requests to see, correct or delete your
        data.
      </li>
    </ul>
    <p>
      Send requests to <Contact />. They are free. We reply within 30 days and may ask you to
      confirm that the email address is yours. If the law allows more time for a complex request, we
      will tell you why within those 30 days.
    </p>

    <h2>12. Children</h2>
    <p>
      Carrova is not directed at children under 18, and we do not knowingly collect their personal
      data. If a child has sent us personal data, tell us and we will delete it.
    </p>

    <h2>13. Security</h2>
    <p>
      The <a href="./compliance">compliance page</a> describes the encryption Carrova uses. No
      system is completely secure. Report a security problem through our{' '}
      <a href={`${REPO}/blob/main/SECURITY.md`}>security policy</a>.
    </p>

    <h2>14. Changes to this policy</h2>
    <p>
      We will post changes here and update the date above. Earlier versions are in the{' '}
      <a href={`${REPO}/commits/main/apps/site/src/legal/privacy.tsx`}>public history</a>.
    </p>
  </>,
);
