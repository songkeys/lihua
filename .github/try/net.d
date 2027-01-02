/* Every address that a program of ours turns to, with the way there. */
#pragma D option quiet
#pragma D option strsize=200

BEGIN { printf("dtrace runs\n"); }
syscall::connect:entry, syscall::connect_nocancel:entry, syscall::connectx:entry, syscall::sendto:entry, syscall::sendmsg:entry { @all[execname, probefunc] = count(); }

syscall::connect:entry, syscall::connect_nocancel:entry
/(execname == "Lihua" || execname == "lihua") && arg2 >= 8/
{
  this->sa = (uint8_t *)copyin(arg1, arg2 < 28 ? arg2 : 28);
  this->fam = this->sa[1];
}
syscall::connect:entry, syscall::connect_nocancel:entry
/(execname == "Lihua" || execname == "lihua") && arg2 >= 8 && this->fam == 2/
{
  printf("\n%Y %s[%d] connect port %d to %d.%d.%d.%d\n", walltimestamp, execname, pid,
    (this->sa[2] << 8) | this->sa[3], this->sa[4], this->sa[5], this->sa[6], this->sa[7]);
  ustack(40);
}
syscall::connect:entry, syscall::connect_nocancel:entry
/(execname == "Lihua" || execname == "lihua") && arg2 >= 8 && this->fam == 30/
{
  printf("\n%Y %s[%d] connect port %d to %02x%02x:%02x%02x:%02x%02x:%02x%02x:%02x%02x:%02x%02x:%02x%02x:%02x%02x\n", walltimestamp, execname, pid,
    (this->sa[2] << 8) | this->sa[3], this->sa[8], this->sa[9], this->sa[10], this->sa[11], this->sa[12], this->sa[13], this->sa[14], this->sa[15],
    this->sa[16], this->sa[17], this->sa[18], this->sa[19], this->sa[20], this->sa[21], this->sa[22], this->sa[23]);
  ustack(40);
}
syscall::sendto:entry, syscall::sendto_nocancel:entry
/(execname == "Lihua" || execname == "lihua") && arg4 != 0/
{
  this->to = (uint8_t *)copyin(arg4, 16);
  printf("\n%Y %s[%d] sendto family %d port %d to %d.%d.%d.%d\n", walltimestamp, execname, pid, this->to[1],
    (this->to[2] << 8) | this->to[3], this->to[4], this->to[5], this->to[6], this->to[7]);
  ustack(40);
}
END { printa("%s %s %@d\n", @all); }
