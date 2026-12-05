using System.Windows.Forms;

namespace SupraAutoPackLe;

internal sealed class GatherAccountPanel : UserControl
{
    private readonly GatherAccountStore _store;
    private readonly TextBox _username=new(){Width=350,MaxLength=256};
    private readonly TextBox _password=new(){Width=350,MaxLength=512,UseSystemPasswordChar=true};
    private readonly Label _state=new(){AutoSize=true,MaximumSize=new Size(650,0)};
    private readonly Button _save=new(){Text="Lưu tài khoản",Width=145,Height=38};
    private readonly Button _clear=new(){Text="Xóa tài khoản",Width=145,Height=38};
    public GatherAccountPanel(GatherAccountStore store,string heading="Tài khoản tập kết")
    {
        _store=store;
        Dock=DockStyle.Fill;
        var layout=new FlowLayoutPanel{Dock=DockStyle.Fill,FlowDirection=FlowDirection.TopDown,
            WrapContents=false,AutoScroll=true,Padding=new Padding(24)};
        layout.Controls.Add(new Label{Text=heading,AutoSize=true,
            Font=new Font("Segoe UI",16,FontStyle.Bold),Margin=new Padding(3,3,3,18)});
        layout.Controls.Add(new Label{Text="Tên đăng nhập",AutoSize=true});
        layout.Controls.Add(_username);
        layout.Controls.Add(new Label{Text="Mật khẩu",AutoSize=true,Margin=new Padding(3,12,3,3)});
        layout.Controls.Add(_password);
        layout.Controls.Add(new Label{Text="Để trống mật khẩu nếu giữ nguyên tài khoản đã lưu.",
            AutoSize=true,MaximumSize=new Size(650,0)});
        var buttons=new FlowLayoutPanel{AutoSize=true,WrapContents=false,Margin=new Padding(0,12,0,8)};
        buttons.Controls.Add(_save);
        buttons.Controls.Add(_clear);
        layout.Controls.Add(buttons);
        layout.Controls.Add(_state);
        Controls.Add(layout);
        _save.Click+=(_,_)=>Save();
        _clear.Click+=(_,_)=>ClearAccount();
        Reload();
    }
    private void Reload()
    {
        _password.Clear();
        try
        {
            var account=_store.Load();
            _username.Text=account?.Username??"";
            _state.Text=account is null?"Chưa lưu tài khoản.":"Đã lưu tài khoản trên Windows.";
        }
        catch
        {
            _username.Clear();
            _state.Text="Không đọc được tài khoản đã lưu. Vui lòng nhập lại.";
        }
    }
    private void Save()
    {
        var username=_username.Text.Trim();
        var password=_password.Text;
        try
        {
            if(password.Length==0)
            {
                var old=_store.Load();
                if(old is not null && string.Equals(old.Username,username,StringComparison.Ordinal))
                    password=old.Password;
            }
            if(username.Length==0 || password.Length==0)
            {
                MessageBox.Show(this,"Vui lòng nhập tên đăng nhập và mật khẩu.","Tài khoản tập kết",
                    MessageBoxButtons.OK,MessageBoxIcon.Warning);
                return;
            }
            _store.Save(new GatherAccount(username,password));
            Reload();
        }
        catch
        {
            MessageBox.Show(this,"Không thể lưu tài khoản. Vui lòng kiểm tra quyền ghi dữ liệu và nhập lại.",
                "Tài khoản tập kết",MessageBoxButtons.OK,MessageBoxIcon.Error);
        }
        finally { _password.Clear(); }
    }
    private void ClearAccount()
    {
        if(MessageBox.Show(this,"Xóa thông tin tài khoản tập kết đã lưu trên máy?",
            "Tài khoản tập kết",MessageBoxButtons.YesNo,MessageBoxIcon.Question)!=DialogResult.Yes)return;
        try { _store.Clear(); Reload(); }
        catch
        {
            MessageBox.Show(this,"Không thể xóa tài khoản đã lưu.","Tài khoản tập kết",
                MessageBoxButtons.OK,MessageBoxIcon.Error);
        }
    }
}
