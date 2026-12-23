import { Contact, mountLegal, REPO } from './page';

mountLegal(
  'Terms of use',
  '23 December 2026',
  <>
    <h2>1. These terms</h2>
    <p>
      These terms are between you and Pratyush Sharma, an individual developer in India (“we”,
      “us”). They apply to this website and to the official Carrova apps for desktop, command line
      and Android (the “apps”). By using them, you accept these terms. If you do not accept them, do
      not use the website or the apps.
    </p>

    <h2>2. The software licence comes first</h2>
    <p>
      The apps are licensed to you under the{' '}
      <a href={`${REPO}/blob/main/LICENSE`}>Apache License, Version 2.0</a> (the “licence”).
      Third-party components have their own licences. Nothing in these terms limits a right the
      licence gives you. If these terms and the licence conflict about the apps, the licence
      applies.
    </p>

    <h2>3. Your responsibilities</h2>
    <p>You are responsible for:</p>
    <ul>
      <li>having the right to access and move the data and devices you use with Carrova;</li>
      <li>
        getting any consent the law requires before you view another person’s messages, calls or
        screen;
      </li>
      <li>following the laws and workplace rules that apply to you;</li>
      <li>
        keeping pairing codes, passphrases and exported files secure. We cannot recover a lost
        passphrase or open a file protected by one.
      </li>
    </ul>

    <h2>4. Backups</h2>
    <p>
      Carrova is not a backup service. Its undo feature may not restore everything. Keep a separate
      copy of important data, and check the receiving device before you erase the original.
    </p>

    <h2>5. Calls and texts</h2>
    <p>
      Calls and texts made through a linked phone use that phone’s mobile service, and your
      carrier’s charges apply.{' '}
      <strong>Do not rely on Carrova to contact emergency services.</strong>
    </p>

    <h2>6. Availability and beta versions</h2>
    <p>
      Versions marked “beta” are unfinished and may contain more errors than other versions. We may
      change or stop offering the website, the apps or updates at any time. We have no obligation to
      provide support. This does not end the rights the licence gives you in copies you already
      have.
    </p>

    <h2>7. Third parties</h2>
    <p>
      GitHub hosts this website, the downloads and the updates, and its own terms apply to its
      service. Other product names and trademarks belong to their owners. Naming a product does not
      mean that its owner endorses Carrova or is connected with it.
    </p>

    <h2>8. No warranty</h2>
    <p>
      To the extent the law allows, the website and the apps are provided “as is” and “as
      available”, without warranties or conditions of any kind, express or implied. This includes
      any warranty of title, non-infringement, merchantability or fitness for a particular purpose.
      Section 7 of the licence also applies to the apps.
    </p>

    <h2>9. Limit of liability</h2>
    <p>
      To the extent the law allows, we are not liable for any indirect, special, incidental or
      consequential loss, or for loss of data, profit, revenue or business, arising from the
      website, the apps or these terms. This applies whatever the legal basis of the claim, and even
      if we knew the loss was possible. Section 8 of the licence also applies to the apps.
    </p>
    <p>
      Nothing in these terms excludes or limits liability that the law does not allow us to exclude
      or limit.
    </p>

    <h2>10. Governing law and consumer rights</h2>
    <p>
      The laws of India govern these terms. If you are a consumer, this does not take away any
      protection that the mandatory law of the country where you live gives you.
    </p>

    <h2>11. Changes</h2>
    <p>
      We may change these terms by posting a new version here with a new date. A new version applies
      to your use of the website and the apps after that date, not to earlier use.
    </p>

    <h2>12. General</h2>
    <p>
      If part of these terms cannot be enforced, the rest stays in effect. If we do not enforce a
      term, we have not given up the right to do so later. The{' '}
      <a href="./privacy.html">privacy policy</a> explains how we handle personal data and is not
      part of this agreement.
    </p>
    <p>
      Contact: <Contact />.
    </p>
  </>,
);
