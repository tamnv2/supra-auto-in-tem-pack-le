using System.Security.Cryptography;
using System.Text.Json;

namespace SupraAutoPackLe;

// This is a dedicated account entered voluntarily by the operator.
// Do not read credentials from the WMS browser profile or include this file in exports.
internal sealed record GatherAccount(string Username,string Password);

internal sealed class GatherAccountStore
{
    private readonly string _path;
    public GatherAccountStore(string root)=>_path=Path.Combine(root,"gather-account.dpapi");

    public GatherAccount? Load()
    {
        if(!File.Exists(_path))return null;
        var plaintext=ProtectedData.Unprotect(File.ReadAllBytes(_path),null,DataProtectionScope.CurrentUser);
        try
        {
            var account=JsonSerializer.Deserialize<GatherAccount>(plaintext);
            if(account is null || string.IsNullOrWhiteSpace(account.Username) || string.IsNullOrEmpty(account.Password))
                throw new InvalidDataException("GATHER_ACCOUNT_INVALID");
            return account;
        }
        finally { CryptographicOperations.ZeroMemory(plaintext); }
    }

    public void Save(GatherAccount account)
    {
        ArgumentNullException.ThrowIfNull(account);
        if(string.IsNullOrWhiteSpace(account.Username)||string.IsNullOrEmpty(account.Password))
            throw new ArgumentException("GATHER_ACCOUNT_REQUIRED");
        var plaintext=JsonSerializer.SerializeToUtf8Bytes(account);
        byte[] encrypted;
        try { encrypted=ProtectedData.Protect(plaintext,null,DataProtectionScope.CurrentUser); }
        finally { CryptographicOperations.ZeroMemory(plaintext); }
        var temporary=_path+"."+Guid.NewGuid().ToString("N")+".tmp";
        try
        {
            File.WriteAllBytes(temporary,encrypted);
            File.Move(temporary,_path,true);
        }
        finally { if(File.Exists(temporary))File.Delete(temporary); }
    }

    public void Clear()=>File.Delete(_path);
}
