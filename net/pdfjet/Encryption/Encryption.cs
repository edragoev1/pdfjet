/*
 * Encryption.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.Globalization;
using System.IO;
using System.Security.Cryptography;

namespace PDFjet.NET {
internal sealed class User {
    public byte[] U;
    public byte[] UE;
    public User(byte[] U, byte[] UE) {
        this.U = U;
        this.UE = UE;
    }
}

internal sealed class Owner {
    public byte[] O;
    public byte[] OE;
    public Owner(byte[] O, byte[] OE) {
        this.O = O;
        this.OE = OE;
    }
}

/// <summary>
/// Encrypts a PDF with 256-bit AES as defined in ISO 32000-2 (PDF 2.0).
/// Pass the encryption object to PDF.SetEncryption. Please see Example_47.
/// </summary>
public class Encryption {
    private readonly byte[] fileEncryptionKey;
    private readonly int objNumber;
    private readonly SHA256 sha256;
    private readonly SHA384 sha384;
    private readonly SHA512 sha512;
    private MemoryStream stream;

    /// <summary>
    /// Creates a new encryption dictionary and adds it to the PDF.
    /// </summary>
    /// <param name="pdf">The parent PDF document.</param>
    /// <param name="passwords">The user and owner passwords.</param>
    /// <param name="permissions">The permissions granted to the user.</param>
    public Encryption(PDF pdf, Passwords passwords, Permissions permissions) {
        // The objects written before the encryption dictionary would not be encrypted.
        if (pdf.GetObjNumber() > 0) {
            pdf.Fail(new InvalidOperationException(
                    "Set the encryption before adding fonts, images or pages to the PDF."));
        }
        // === Generate a random 256-bit (32-byte) File Encryption Key ===
        this.fileEncryptionKey = new byte[32]; // 32 bytes for AES-256
        using (RandomNumberGenerator rng = RandomNumberGenerator.Create()) {
            rng.GetBytes(this.fileEncryptionKey); // Fills the array with cryptographically strong random bytes
        }

        stream = new MemoryStream((int) Math.Pow(2, 15));  // 32 KB buffer
        sha256 = SHA256.Create();
        sha384 = SHA384.Create();
        sha512 = SHA512.Create();

        // The passwords prepared with SASLprep, as PDF 2.0 asks of AES-256, so
        // that a reader that prepares them opens the PDF: an accented letter
        // typed as a letter and an accent, a full-width letter or a no-break
        // space were taken as they were (review of 11 October 2026, #27)
        byte[] userPasswordBytes = PasswordBytes(pdf, passwords.GetUserPassword());
        byte[] ownerPasswordBytes = PasswordBytes(pdf, passwords.GetOwnerPassword());

        User user = ComputeUserKeys(userPasswordBytes);
        Owner owner = ComputeOwnerKeys(ownerPasswordBytes, user.U);

        CryptographicOperations.ZeroMemory(userPasswordBytes);
        CryptographicOperations.ZeroMemory(ownerPasswordBytes);

        stream.Dispose();
        sha256.Dispose();
        sha384.Dispose();
        sha512.Dispose();

        // === Encryption Dictionary ===
        pdf.NewObj();
        pdf.Append(Token.BeginDictionary);
        pdf.Append("/Filter /Standard\n");
        pdf.Append("/V 5\n");           // Algorithm 2.A / 2.B
        pdf.Append("/R 6\n");           // Security revision 6 (strong password hashing)
        // The length of the file key in bits, which PDF 2.0 leaves optional for
        // V 5 but Adobe Acrobat asks for: without it, it cannot decrypt the file
        pdf.Append("/Length 256\n");
        pdf.Append("/CF <<\n");
        pdf.Append("/StdCF <<\n");
        pdf.Append("/CFM /AESV3\n");    // AESV3 = AES-256 in CBC
        pdf.Append("/Length 32\n");     // 32 bytes = 256-bit file key
        pdf.Append("/AuthEvent /DocOpen\n");
        pdf.Append(">>\n");
        pdf.Append(">>\n");
        pdf.Append("/StmF /StdCF\n");
        pdf.Append("/StrF /StdCF\n");

        pdf.Append("/U <");             // === User Key (U) ===
        pdf.Append(ToHex(user.U));
        pdf.Append(">\n");

        pdf.Append("/O <");             // === Owner Key (O) ===
        pdf.Append(ToHex(owner.O));
        pdf.Append(">\n");

        pdf.Append("/UE <");            // === User Encryption Key (UE) ===
        pdf.Append(ToHex(user.UE));
        pdf.Append(">\n");

        pdf.Append("/OE <");            // === Owner Encryption Key (OE) ===
        pdf.Append(ToHex(owner.OE));
        pdf.Append(">\n");

        pdf.Append("/EncryptMetadata true\n");

        // A PDF/UA file grants the permission to extract content for
        // accessibility, as ISO 14289-1 7.16 requires. The compliance has to
        // be set before the encryption for this to apply.
        // The permissions of the caller are not changed.
        UserAccess access = permissions.GetAccess();
        if (pdf.IsTagged()) {
            access |= UserAccess.EXTRACT_CONTENTS_FOR_ACCESSIBILITY;
        }

        // The flags specifying which operations shall be permitted, with the
        // reserved bits 7, 8 and 13 to 32 set as ISO 32000-2 Table 22 requires,
        // so the value is negative.
        uint p = (uint) access | 0xFFFFF0C0;
        pdf.Append("/P ");
        pdf.Append(((int) p).ToString(CultureInfo.InvariantCulture));
        pdf.Append("\n");

        // Create the unencrypted block per Algorithm 10
        byte[] perms = CreateUnencryptedPermsBlock(p);
        perms[8]  = (byte) 'T'; // 'T' for EncryptMetadata true
        perms[9]  = (byte) 'a';
        perms[10] = (byte) 'd';
        perms[11] = (byte) 'b';
        RandomNumberGenerator.Fill(perms.AsSpan(12, 4));    // Bytes 12 to 15 are random, and ignored

        // A 16-byte string, encrypted with the file encryption key,
        // that contains an encrypted copy of the permissions flags.
        // For more information, see 7.6.4.4, "Password algorithms".
        byte[] encryptedPermsBlock = AES256.EncryptECB(perms, fileEncryptionKey);

        pdf.Append("/Perms <");
        pdf.Append(ToHex(encryptedPermsBlock));
        pdf.Append(">\n");

        pdf.Append(Token.EndDictionary);
        pdf.EndObj();

        objNumber = pdf.GetObjNumber();
    }

    /// <summary>Returns a copy of the randomly generated file encryption key.</summary>
    internal byte[] GetKey() {
        return (byte[]) fileEncryptionKey.Clone();
    }

    /// <summary>Returns the object number of the encryption dictionary.</summary>
    internal int GetObjNumber() {
        return objNumber;
    }

    // Returns the bytes of the password as ISO 32000-2 algorithm 2.A says:
    // prepared with SASLprep, in UTF-8, at most 127 of them. A password that
    // SASLprep refuses fails the PDF.
    private static byte[] PasswordBytes(PDF pdf, String password) {
        try {
            return SASLprep.PasswordBytes(password);
        } catch (ArgumentException e) {
            pdf.Fail(e);
            throw;
        }
    }

    /// <summary>
    /// Computes a hash value based on the provided password, salt and an user key U.
    /// </summary>
    /// <param name="password">
    /// The password (either user or owner password) to be hashed.
    /// </param>
    /// <param name="salt">
    /// The 8-byte validation or key salt.
    /// </param>
    /// <param name="U">
    /// The 48-byte user key, required for verifying or creating the owner key.
    /// Provide an empty byte array when hashing the user password.
    /// </param>
    /// <returns>
    /// Returns a 32-byte hash value derived from the password, salt and user key U.
    /// </returns>
    private byte[] ComputeHash(
            byte[] password,
            byte[] salt,
            byte[] U) {
        // Take the SHA-256 hash of the original input to the algorithm and name the resulting 32 bytes, K.
        byte[] K = sha256.ComputeHash(Concatenate(password, salt, U));

        // Perform the following steps (a)-(d) 64 times or more:
        int round = 0;
        while (true) {
            round++;    // !!! This appears not to match the specification, but it works !!!
            // a) Make a new string, K1, consisting of 64 repetitions of the sequence:
            //    password, K, U
            byte[] K1 = ComputeK1(password, K, U);

            // b) Encrypt K1 with the AES-128 (CBC, no padding) algorithm,
            //    using the first 16 bytes of K as the key and the second
            //    16 bytes of K as the initialization vector.
            //    The result of this encryption is E.
            byte[] tempKey = new byte[16];
            Array.Copy(K, 0, tempKey, 0, 16);
            byte[] tempIV = new byte[16];
            Array.Copy(K, 16, tempIV, 0, 16);
            byte[] E = AES128.EncryptK1(K1, tempKey, tempIV); // Algorithm 2.B, Step (b)

            // --- Steps (c) & (d): Common to all rounds ---
            // c) Taking the first 16 bytes of E as an unsigned big-endian integer...
            int algorithm = NextHashAlgorithm(E);
            // d) Using the hash algorithm determined in step c, take the hash of E.
            if (algorithm == 0) {
                K = sha256.ComputeHash(E);
            } else if (algorithm == 1) {
                K = sha384.ComputeHash(E);
            } else if (algorithm == 2) {
                K = sha512.ComputeHash(E);
            }

            // --- Steps (e) & (f): The Termination Check (For rounds 64+ only) ---
            // Following 64 rounds (round number 0 to round number 63),
            // do the following, starting with round number 64:
            if (round >= 64 && E[E.Length - 1] <= (round - 32)) {
                break;
            }
        }

        byte[] finalOutput = new byte[32];
        Array.Copy(K, 0, finalOutput, 0, 32);
        return finalOutput;
    }

    private byte[] ComputeK1(byte[] password, byte[] K, byte[] U) {
        stream.SetLength(0);        // Reset the stream
        for (int i = 0; i < 64; i++) {
            stream.Write(password, 0, password.Length);
            stream.Write(K, 0, K.Length);
            stream.Write(U, 0, U.Length);
        }
        return stream.ToArray();    // Return K1
    }

    /// <summary>
    /// Analyzes the first 16 bytes of the 'E' to determine the next hash algorithm to use.
    /// </summary>
    /// <param name="E">The output from the encryption step.</param>
    /// <returns>The number of the chosen hash algorithm (0 -> SHA256, 1 -> SHA384, or 2 -> SHA512).</returns>
    private int NextHashAlgorithm(byte[] E) {
        if (E.Length < 16) {
            throw new ArgumentException("The input array must be at least 16 bytes long.", nameof(E));
        }
        // PDF 2.0 specification states:
        // "Taking the first 16 bytes of E as an unsigned big-endian integer, compute the remainder, modulo 3."
        // DeepSeek and Lumo confirm this statement is correct:
        // "The sum of all bytes mod 3 is equivalent to taking the modulo 3 of the whole number."
        int sum = 0;
        for (int i = 0; i < 16; i++) {
            sum += E[i];
        }
        return sum % 3;
    }

    private string ToHex(byte[] bytes) {
        char[] hex = new char[bytes.Length * 2];
        const string HEX_CHARS = "0123456789abcdef";
        for (int i = 0; i < bytes.Length; i++) {
            hex[i * 2]     = HEX_CHARS[bytes[i] >> 4];
            hex[i * 2 + 1] = HEX_CHARS[bytes[i] & 0x0F];
        }
        return new string(hex);
    }

    // 7.6.4.4.7
    // Algorithm 8: Computing the encryption dictionary’s U (user password) and
    // UE (user encryption) values (Security handlers of revision 6)
    // a) Generate 16 random bytes of data using a strong random number generator. The first 8 bytes are the
    //    User Validation Salt. The second 8 bytes are the User Key Salt. Compute the 32-byte hash using algorithm
    //    2.B with an input string consisting of the UTF-8 password concatenated with the User Validation Salt.
    //    The 48- byte string consisting of the 32-byte hash followed by the User Validation Salt followed by the
    //    User Key Salt is stored as the U key.
    //
    // b) Compute the 32-byte hash using algorithm 2.B with an input string consisting of the UTF-8 password
    //    concatenated with the User Key Salt. Using this hash as the key, encrypt the file encryption key using
    //    AES-256 in CBC mode with no padding and an initialization vector of zero. The resulting 32-byte string is
    //    stored as the UE key.
    internal User ComputeUserKeys(byte[] userPasswordBytes) {
        byte[] randomBytes = new byte[16];
        using (RandomNumberGenerator rng = RandomNumberGenerator.Create()) {
            rng.GetBytes(randomBytes);
        }

        byte[] userValidationSalt = new byte[8];
        byte[] userKeySalt = new byte[8];
        Array.Copy(randomBytes, 0, userValidationSalt, 0, 8);
        Array.Copy(randomBytes, 8, userKeySalt, 0, 8);

        byte[] hash = ComputeHash(userPasswordBytes, userValidationSalt, new byte[] {});
        byte[] U = Concatenate(hash, userValidationSalt, userKeySalt);

        hash = ComputeHash(userPasswordBytes, userKeySalt, new byte[] {});
        byte[] UE = AES256.EncryptWithZeroIV(fileEncryptionKey, hash);

        return new User(U, UE);
    }

    // 7.6.4.4.8
    // Algorithm 9: Computing the encryption dictionary’s O (owner password)
    // and OE (owner encryption) values (Security handlers of revision 6)
    // a) Generate 16 random bytes of data using a strong random number generator. The first 8 bytes are the
    //    Owner Validation Salt. The second 8 bytes are the Owner Key Salt. Compute the 32-byte hash using
    //    algorithm 2.B with an input string consisting of the UTF-8 password concatenated with the Owner
    //    Validation Salt and then concatenated with the 48-byte U string as generated in Algorithm 8. The 48-byte
    //    string consisting of the 32-byte hash followed by the Owner Validation Salt followed by the Owner Key
    //    Salt is stored as the O key.
    // b) Compute the 32-byte hash using 7.6.4.3.3, "Algorithm 2.B: Computing a hash (revision 6 and later)" with
    //    an input string consisting of the UTF-8 password concatenated with the Owner Key Salt and then
    //    concatenated with the 48-byte U string as generated in 7.6.4.4.6, "Algorithm 8: Computing the
    //    encryption dictionary’s U (user password) and UE (user encryption) values (Security handlers of
    //    revision 6)". Using this hash as the key, encrypt the file encryption key using AES-256 in CBC mode with
    //    no padding and an initialization vector of zero. The resulting 32-byte string is stored as the OE key.
    internal Owner ComputeOwnerKeys(byte[] ownerPasswordBytes, byte[] U) {
        byte[] randomBytes = new byte[16];
        using (RandomNumberGenerator rng = RandomNumberGenerator.Create()) {
            rng.GetBytes(randomBytes);
        }

        byte[] ownerValidationSalt = new byte[8];
        byte[] ownerKeySalt = new byte[8];
        Array.Copy(randomBytes, 0, ownerValidationSalt, 0, 8);
        Array.Copy(randomBytes, 8, ownerKeySalt, 0, 8);

        byte[] hash = ComputeHash(ownerPasswordBytes, ownerValidationSalt, U);
        byte[] O = Concatenate(hash, ownerValidationSalt, ownerKeySalt);

        hash = ComputeHash(ownerPasswordBytes, ownerKeySalt, U);
        byte[] OE = AES256.EncryptWithZeroIV(fileEncryptionKey, hash);

        return new Owner(O, OE);
    }

    internal byte[] Concatenate(byte[] array1, byte[] array2, byte[] array3) {
        // Create a new array with the combined length all three arrays
        byte[] result = new byte[array1.Length + array2.Length + array3.Length];

        // Copy the first array into the result
        Array.Copy(array1, 0, result, 0, array1.Length);

        // Copy the second array into the result, starting after the first array's data
        Array.Copy(array2, 0, result, array1.Length, array2.Length);

        // Copy the third array into the result, starting after the first array's data
        Array.Copy(array3, 0, result, array1.Length + array2.Length, array3.Length);

        return result;
    }

    internal static byte[] CreateUnencryptedPermsBlock(uint permissionsValue) {
        // Step a: Extend the 32-bit permission to 64 bits with upper 32 bits set to 1
        ulong extendedPermissions = 0xFFFF_FFFF_0000_0000UL | permissionsValue;

        // Step b: Get the 8 bytes of the permission in little-endian order
        byte[] permsBlock = new byte[16];
        byte[] permissionBytes = BitConverter.GetBytes(extendedPermissions);
        Array.Copy(permissionBytes, 0, permsBlock, 0, 8);

        // Bytes 8-15 remain 0 for now (will be filled with validation code)
        return permsBlock;
    }
}   // End of Encryption.cs
}   // End of namespace PDFjet.NET
