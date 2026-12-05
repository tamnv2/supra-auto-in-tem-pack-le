using System.Security.Cryptography;
using System.Text.Json;

namespace SupraAutoPackLe;

internal sealed record GatherSession(string? Token,string? Binding,bool Paused);
internal sealed class GatherSessionStore(string root)
{
    private string PathName=>Path.Combine(root,"gather-session.dpapi");
    public GatherSession Load()
    {
        if(!File.Exists(PathName))return new(null,null,false);
        try
        {
            var bytes=ProtectedData.Unprotect(File.ReadAllBytes(PathName),null,DataProtectionScope.CurrentUser);
            try
            {
                var state=JsonSerializer.Deserialize<GatherSession>(bytes)??throw new InvalidDataException();
                if(state.Token!=null && (string.IsNullOrWhiteSpace(state.Token)||string.IsNullOrWhiteSpace(state.Binding)||state.Paused))
                    throw new InvalidDataException();
                return state;
            }
            finally{CryptographicOperations.ZeroMemory(bytes);}
        }
        catch{throw new GatherFailure("Không đọc được phiên tập kết đã lưu. Không tự đăng nhập lại.");}
    }
    public void Save(GatherSession state)
    {
        var bytes=JsonSerializer.SerializeToUtf8Bytes(state);
        byte[] encrypted;
        try{encrypted=ProtectedData.Protect(bytes,null,DataProtectionScope.CurrentUser);}
        finally{CryptographicOperations.ZeroMemory(bytes);}
        var temp=PathName+"."+Guid.NewGuid().ToString("N")+".tmp";
        try
        {
            using(var file=new FileStream(temp,FileMode.CreateNew,FileAccess.Write,FileShare.None))
            {file.Write(encrypted);file.Flush(true);}
            File.Move(temp,PathName,true);
        }
        finally{if(File.Exists(temp))File.Delete(temp);}
    }
    public static string Bind(GatherAccount account,GatherAccount client)
    {
        var bytes=JsonSerializer.SerializeToUtf8Bytes(new[]{account,client});
        try{return Convert.ToHexString(SHA256.HashData(bytes));}
        finally{CryptographicOperations.ZeroMemory(bytes);}
    }
}
